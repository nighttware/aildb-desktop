//! How a window is started: with what it is drawn, and what is done
//! where it does not open (`docs/desktop.md`, On Windows). The window
//! of aildb and the one of the installer are both opened by `open`.
//!
//! iced draws with the graphics card and takes the processor where
//! the card gives it nothing. On Windows it is always given
//! something: where there is no card, DirectX 12 has an adapter of
//! its own that draws with the processor, and with the one of
//! Windows 10 the window did not open. So there the card is looked for
//! first, and without one the processor draws from the start.

use std::ffi::OsStr;
use std::time::Duration;

use aildb::error::Result;

/// The variable by which iced is told what to draw with, and its
/// value for the processor.
pub const BACKEND: &str = "ICED_BACKEND";
pub const SOFTWARE: &str = "tiny-skia";

/// For how long after its start a window that fails is taken for one
/// that did not open.
pub const OPENING: Duration = Duration::from_secs(10);

/// What a window is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawing {
    /// what the variable names
    Named,
    /// not chosen yet: the card is being asked for
    Asked,
    Card,
    Processor,
}

/// What a window is drawn with, given the value of the variable and
/// whether there is a card. The card is not asked for where the
/// variable names something; an empty value names nothing, as iced
/// reads it.
pub fn drawing(named: Option<&OsStr>, card: impl FnOnce() -> bool) -> Drawing {
    match named {
        Some(value) if !value.is_empty() => Drawing::Named,
        _ if card() => Drawing::Card,
        _ => Drawing::Processor,
    }
}

/// Whether a window that failed is started again with the processor:
/// one that failed while the card was asked for, or that the card drew
/// and that failed as it opened. The second is started with the
/// variable set, so there is no third.
pub fn again(drawing: Drawing, after: Duration) -> bool {
    match drawing {
        Drawing::Asked => true,
        Drawing::Card => after < OPENING,
        Drawing::Named | Drawing::Processor => false,
    }
}

/// A window opened by `window`, which returns when it is closed.
/// `program` is the name that a message about it has. On a system
/// that is not Windows this is `window` alone.
pub fn open(program: &'static str, window: impl FnOnce() -> Result<()>) -> Result<()> {
    #[cfg(windows)]
    return system::open_with(program, system::card, window);
    #[cfg(not(windows))]
    {
        let _ = program;
        window()
    }
}

#[cfg(windows)]
pub mod system {
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, PoisonError};
    use std::time::Instant;

    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
    use windows::Win32::Graphics::Direct3D12::{D3D12CreateDevice, ID3D12Device};
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIFactory1,
    };

    use windows::Win32::System::Diagnostics::Debug::{
        EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
    };

    use super::*;

    /// The adapter of Windows that draws with the processor, by the
    /// numbers of its maker and of itself: where it is the only one
    /// it may be listed without the flag of software.
    const BASIC_RENDER: (u32, u32) = (0x1414, 0x8c);

    /// What the window is drawn with by now, and since when: read by
    /// what is called when the program fails.
    static STAGE: Mutex<Option<(Drawing, Instant)>> = Mutex::new(None);

    fn stage(drawing: Drawing) {
        *STAGE.lock().unwrap_or_else(PoisonError::into_inner) = Some((drawing, Instant::now()));
    }

    /// Whether a failure now is one that a second start answers. It
    /// waits for nothing: the thread that failed may hold the stage.
    fn opening() -> bool {
        STAGE
            .try_lock()
            .ok()
            .and_then(|stage| *stage)
            .is_some_and(|(drawing, since)| again(drawing, since.elapsed()))
    }

    /// `open`, with what says whether there is a card. The start is
    /// guarded before the card is asked for: the driver that is asked
    /// may itself end the program.
    pub fn open_with(
        program: &'static str,
        card: impl FnOnce() -> bool,
        window: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        // SAFETY: the function lives as long as the program.
        unsafe { SetUnhandledExceptionFilter(Some(ended)) };

        // iced and what it draws with panic for some failures of a
        // card. The hook is run before anything is unwound, so the
        // second start does not wait for what the first one holds
        let main = std::thread::current().id();
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            before(info);
            if std::thread::current().id() != main {
                return;
            }
            if opening() && restart() {
                std::process::exit(0);
            }
            message(program, &info.to_string());
        }));

        let drawing = drawing(std::env::var_os(BACKEND).as_deref(), || {
            stage(Drawing::Asked);
            card()
        });
        stage(drawing);
        if drawing == Drawing::Processor {
            // SAFETY: the window is not open yet, and no other thread
            // of the program reads or writes a variable.
            unsafe { std::env::set_var(BACKEND, SOFTWARE) };
        }

        let result = window();
        if let Err(error) = &result {
            if opening() && restart() {
                return Ok(());
            }
            message(program, &error.to_string());
        }
        result
    }

    /// What the system calls before it ends the program for a fault,
    /// as the software of DirectX makes on some machines: a window
    /// that was opening is started again. It answers whether the fault
    /// is done with (1) or goes on to Windows (0). Nothing is said in
    /// a message: the program may hold what one needs.
    unsafe extern "system" fn ended(_: *const EXCEPTION_POINTERS) -> i32 {
        i32::from(opening() && restart())
    }

    /// Whether a card of the machine can draw: one that is no
    /// software and of which DirectX 12 makes a device.
    pub fn card() -> bool {
        // SAFETY: the calls take no pointer of ours but the one of the
        // result, which D3D12CreateDevice lets be null: it then says
        // whether a device would be made, and makes none.
        unsafe {
            let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
                return false;
            };
            (0..)
                .map_while(|n| factory.EnumAdapters1(n).ok())
                .any(|adapter| {
                    hardware(&adapter)
                        && D3D12CreateDevice::<_, ID3D12Device>(
                            &adapter,
                            D3D_FEATURE_LEVEL_11_0,
                            std::ptr::null_mut(),
                        )
                        .is_ok()
                })
        }
    }

    fn hardware(adapter: &IDXGIAdapter1) -> bool {
        // SAFETY: the adapter is one that the factory gave.
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            return false;
        };
        desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
            && (desc.VendorId, desc.DeviceId) != BASIC_RENDER
    }

    /// This program started again with its arguments, drawn with the
    /// processor; whether it was started. It is once: a second thread
    /// that fails meanwhile starts nothing.
    fn restart() -> bool {
        static DONE: AtomicBool = AtomicBool::new(false);
        if DONE.swap(true, Ordering::SeqCst) {
            return false;
        }
        let Ok(this) = std::env::current_exe() else {
            return false;
        };
        Command::new(this)
            .args(std::env::args_os().skip(1))
            .env(BACKEND, SOFTWARE)
            .spawn()
            .is_ok()
    }

    /// Why the window is not there, in one of the system: a program
    /// started from the desktop has no console to say it on. It is
    /// shown from a thread of its own, since the one of the window
    /// may be in the middle of a message of the system. Its title is
    /// not the one of the window, by which `tools/window-check.sh`
    /// knows that a window opened.
    fn message(program: &'static str, why: &str) {
        let why = format!("The window failed and was closed.\n\n{why}");
        let _ = std::thread::spawn(move || {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(format!("{program}: error"))
                .set_description(why)
                .show();
        })
        .join();
    }
}
