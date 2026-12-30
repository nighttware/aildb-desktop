//! `make shots` writes its pictures and touches no other file of the
//! directory it is given. Cargo is a script here that writes what the
//! tests of the window would.
#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;

/// `make shots` with a cargo that writes `drawn` as its picture, and
/// fails for the package of the installer if it is told to.
fn shots(top: &Path, dir: &Path, drawn: &str, fails: bool) -> bool {
    let cargo = top.join("cargo.sh");
    fs::write(
        &cargo,
        format!(
            "#!/bin/sh\ncase \"$*\" in *aildb-installer*) name=step; {} ;; *) name=view ;; esac\n\
             test ! -e \"$AILDB_GUI_SHOTS/$name-wgpu.png\" || exit 9\n\
             printf %s '{drawn}' > \"$AILDB_GUI_SHOTS/$name-wgpu.png\"\n",
            if fails { "exit 1" } else { ":" }
        ),
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let ran = Command::new("make")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        // of the make that runs this test, if one does
        .env_remove("MAKEFLAGS")
        .env_remove("MFLAGS")
        .env_remove("MAKELEVEL")
        .arg("shots")
        .arg(format!("CARGO=sh '{}'", cargo.display()))
        .arg(format!("DIR={}", dir.display()))
        .output()
        .unwrap();
    ran.status.success()
}

#[test]
fn the_pictures_are_replaced_and_nothing_else_is() {
    let top = tempfile::tempdir().unwrap();
    // a name with a space is one directory
    let dir = top.path().join("my pictures");
    fs::create_dir(&dir).unwrap();
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
    fs::write(dir.join("baseline-wgpu.png"), "mine").unwrap();
    fs::write(dir.join("other-tiny-skia.png"), "mine too").unwrap();

    assert!(shots(top.path(), &dir, "first", false));
    assert_eq!(
        (read("view-wgpu.png"), read("step-wgpu.png")),
        ("first".into(), "first".into())
    );
    assert!(shots(top.path(), &dir, "second", false));
    assert_eq!(
        (read("view-wgpu.png"), read("step-wgpu.png")),
        ("second".into(), "second".into())
    );

    // a run that fails leaves those of the run before
    assert!(!shots(top.path(), &dir, "third", true));
    assert_eq!(
        (read("view-wgpu.png"), read("step-wgpu.png")),
        ("second".into(), "second".into())
    );

    assert_eq!(read("baseline-wgpu.png"), "mine");
    assert_eq!(read("other-tiny-skia.png"), "mine too");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
}
