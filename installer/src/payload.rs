//! A payload: what one variant of aildb puts on a machine, as a tar
//! archive compressed by gzip whose files are at its top, the
//! executables `aildb-desktop` and `aildb` among them. The variants
//! of the processor and of Vulkan, or the one of macOS, are in the
//! installer itself; another is a file.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use aildb::error::{Error, Result};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use tar::{Archive, EntryType};

use crate::fetch::Remote;
use crate::manifest::Manifest;

/// An external payload archive packaged beside the installer (as in
/// the Windows MSI) whose expected digest and length were recorded
/// when the installer was built (`AILDB_EXTERNAL_PAYLOAD_DIR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct External<'a> {
    pub variant: &'static str,
    pub sha256: &'a str,
    pub bytes: u64,
}

include!(concat!(env!("OUT_DIR"), "/carried.rs"));

/// The directory beside the running executable where packaged payload
/// archives live when not embedded in the executable itself (as on
/// Windows, where the MSI places them beside `aildb-installer.exe`).
fn payloads_dir() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("payloads"))
}

/// The names of the variants carried embedded in the executable or
/// listed in `external` when `dir` is present. Builds without
/// build-time `external` records never discover sibling archives.
pub fn carried_in(dir: Option<&Path>, external: &[External<'_>]) -> Vec<&'static str> {
    let mut all: Vec<&'static str> = CARRIED.iter().map(|(name, _)| *name).collect();
    if !external.is_empty() && dir.is_some_and(Path::is_dir) {
        for ext in external {
            if !all.contains(&ext.variant) {
                all.push(ext.variant);
            }
        }
    }
    all
}

/// Read `path` into memory and verify its exact length and SHA-256
/// digest against `ext` before any unpacking or probing.
fn read_verified(path: &Path, ext: &External<'_>) -> Result<Payload> {
    let meta = fs::symlink_metadata(path).map_err(|e| {
        Error::invalid(format!(
            "the payload {} at {} cannot be read: {e}",
            ext.variant,
            path.display()
        ))
    })?;
    if !meta.is_file() {
        return Err(Error::invalid(format!(
            "the payload {} at {} is not a regular file",
            ext.variant,
            path.display()
        )));
    }
    let file =
        File::open(path).map_err(|e| Error::io(format!("cannot open {}", path.display()), e))?;
    let mut buf = Vec::new();
    file.take(ext.bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| Error::io(format!("cannot read {}", path.display()), e))?;
    let got_len = buf.len() as u64;
    if got_len != ext.bytes {
        let len_desc = if got_len > ext.bytes {
            format!("more than {} bytes", ext.bytes)
        } else {
            format!("{got_len} bytes")
        };
        return Err(Error::invalid(format!(
            "the payload {} at {} is {len_desc}, expected {} bytes",
            ext.variant,
            path.display(),
            ext.bytes
        )));
    }
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(&buf) {
        let _ = write!(hex, "{byte:02x}");
    }
    if hex != ext.sha256 {
        return Err(Error::invalid(format!(
            "the payload {} at {} has SHA-256 {hex}, expected {}",
            ext.variant,
            path.display(),
            ext.sha256
        )));
    }
    Ok(Payload::Bytes(Arc::from(buf)))
}

/// The payload of `variant` embedded in the executable, or verified
/// from `<variant>.tar.gz` inside `dir` when `variant` is recorded
/// in `external`. Unlisted archives are ignored (`Ok(None)`); listed
/// archives whose file is missing, changed, or unreadable fail
/// before probing or installation.
pub fn beside(
    dir: Option<&Path>,
    external: &[External<'_>],
    variant: &str,
) -> Result<Option<Payload>> {
    if let Some((_, bytes)) = CARRIED.iter().find(|(name, _)| *name == variant) {
        return Ok(Some(Payload::Carried(bytes)));
    }
    let Some(ext) = external.iter().find(|e| e.variant == variant) else {
        return Ok(None);
    };
    let Some(dir) = dir.filter(|d| d.is_dir()) else {
        return Ok(None);
    };
    let path = dir.join(format!("{variant}.tar.gz"));
    read_verified(&path, ext).map(Some)
}

/// The names of the variants that are carried by this installer
/// (embedded in the executable or recorded as external archives when
/// `payloads/` is present beside it).
pub fn carried() -> Vec<&'static str> {
    carried_in(payloads_dir().as_deref(), EXTERNAL)
}

/// The payload of CUDA, which is too large to carry: where a release
/// has it, with its SHA-256 and its size, as the build of the
/// installer was told them (`AILDB_CUDA_URL`, `AILDB_CUDA_SHA256`,
/// `AILDB_CUDA_BYTES`). An installer built without them knows none.
pub fn cuda() -> Option<Remote> {
    let url = option_env!("AILDB_CUDA_URL").filter(|v| !v.is_empty())?;
    let sha256 = option_env!("AILDB_CUDA_SHA256").filter(|v| !v.is_empty())?;
    let bytes = option_env!("AILDB_CUDA_BYTES").and_then(|v| v.parse().ok());
    Some(Remote {
        url: url.to_string(),
        sha256: sha256.to_ascii_lowercase(),
        bytes: bytes.unwrap_or(0),
    })
}

/// The variants this installer has or can fetch.
pub fn offered() -> Vec<&'static str> {
    let mut all = carried();
    if cuda().is_some() {
        all.push("cuda");
    }
    all
}

/// Where the bytes of a payload are.
#[derive(Clone, Debug)]
pub enum Payload {
    /// In this executable.
    Carried(&'static [u8]),
    /// Verified bytes loaded from an external archive packaged beside
    /// this executable.
    Bytes(Arc<[u8]>),
    /// In a file.
    File(PathBuf),
}

impl Payload {
    /// The payload of a variant that this installer carries (embedded
    /// in the executable or verified from `payloads/` beside it).
    pub fn of(variant: &str) -> Result<Option<Payload>> {
        beside(payloads_dir().as_deref(), EXTERNAL, variant)
    }

    fn open(&self) -> Result<Archive<GzDecoder<Box<dyn Read + '_>>>> {
        let bytes: Box<dyn Read + '_> = match self {
            Payload::Carried(bytes) => Box::new(*bytes),
            Payload::Bytes(bytes) => Box::new(bytes.as_ref()),
            Payload::File(path) => Box::new(
                File::open(path)
                    .map_err(|e| Error::io(format!("cannot open {}", path.display()), e))?,
            ),
        };
        Ok(Archive::new(GzDecoder::new(bytes)))
    }

    /// The files of the payload, each by its path in it. A payload
    /// that is no such archive, or has in it anything but files and
    /// directories under its top, is not valid.
    pub fn names(&self) -> Result<Vec<PathBuf>> {
        Ok(self.files()?.into_iter().map(|(name, _)| name).collect())
    }

    /// The files of the payload, each by its path in it and with
    /// the bytes that it has once it is written, as the archive says
    /// them before each file: what the disk is asked to have room
    /// for before one is written.
    pub fn files(&self) -> Result<Vec<(PathBuf, u64)>> {
        let mut names = Vec::new();
        let mut archive = self.open()?;
        for entry in archive.entries().map_err(not_valid)? {
            let entry = entry.map_err(not_valid)?;
            let path = inside(&entry.path().map_err(not_valid)?)?;
            match entry.header().entry_type() {
                EntryType::Regular => {
                    let bytes = entry.header().size().map_err(not_valid)?;
                    names.push((path, bytes));
                }
                EntryType::Directory => {}
                other => {
                    return Err(Error::invalid(format!(
                        "the payload has {} as {other:?}, which is no file",
                        path.display()
                    )));
                }
            }
        }
        Ok(names)
    }

    /// The files of the payload written under `into`, each named in
    /// the manifest before it is written.
    pub fn unpack(&self, into: &Path, manifest: &mut Manifest) -> Result<()> {
        let mut archive = self.open()?;
        for entry in archive.entries().map_err(not_valid)? {
            let mut entry = entry.map_err(not_valid)?;
            let path = into.join(inside(&entry.path().map_err(not_valid)?)?);
            match entry.header().entry_type() {
                EntryType::Directory => manifest.directory(&path)?,
                EntryType::Regular => {
                    if let Some(parent) = path.parent() {
                        manifest.directory(parent)?;
                    }
                    manifest.claim(&path)?;
                    // the mode of the entry goes with it, so that an
                    // executable is one
                    entry
                        .unpack(&path)
                        .map_err(|e| Error::io(format!("cannot write {}", path.display()), e))?;
                }
                other => {
                    return Err(Error::invalid(format!(
                        "the payload has {} as {other:?}, which is no file",
                        path.display()
                    )));
                }
            }
        }
        Ok(())
    }
}

/// Whether the files of an installation have room on the disk of
/// the directory they are written to: `bytes` of them and the margin
/// of a fetch, where `free` can be written in `dir`. Too little is
/// an error that says the three, before a file is written: an
/// installation that fills the disk halfway is taken away again,
/// and one over another needs the room of both until it is whole.
/// Where the system does not say what is free, the files are
/// written. A test gives a number of its own, as it does of a fetch.
pub fn room_for(bytes: u64, free: Option<u64>, dir: &Path) -> Result<()> {
    let margin = crate::fetch::MARGIN;
    match free {
        Some(free) if free < bytes.saturating_add(margin) => Err(Error::invalid(format!(
            "the files that are installed are {} bytes, and {} bytes are free on the disk of {}, of which {} are left free: nothing was written. Make room, and it is installed",
            bytes,
            free,
            dir.display(),
            margin
        ))),
        _ => Ok(()),
    }
}

fn not_valid(e: std::io::Error) -> Error {
    Error::invalid(format!("the payload is not valid: {e}"))
}

/// The path of an entry, which stays under the directory the payload
/// is unpacked into: it has names alone.
fn inside(path: &Path) -> Result<PathBuf> {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => clean.push(name),
            Component::CurDir => {}
            _ => {
                return Err(Error::invalid(format!(
                    "the payload has the path {}, which leaves its directory",
                    path.display()
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(Error::invalid("the payload has an entry with no name"));
    }
    Ok(clean)
}
