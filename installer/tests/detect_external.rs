//! External payload discovery and digest verification before probing
//! (`detect::look`), in its own process so its temporary probe
//! directory never overlaps `detect.rs`'s check of `/tmp`.
#![cfg(unix)]

mod common;

use std::fmt::Write;
use std::fs;

use aildb::error::Error;
use aildb_installer::detect::{self, Device};
use aildb_installer::payload::{self, External};
use aildb_installer::system::Env;
use common::{CARD, PROCESSOR, aildb, payload_of};
use sha2::{Digest, Sha256};

fn hex_sha256(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[test]
fn unlisted_or_changed_external_archive_is_rejected_before_probing() {
    let top = tempfile::tempdir().unwrap();
    let payloads = top.path().join("payloads");
    fs::create_dir_all(&payloads).unwrap();
    let marker = top.path().join("probed");

    let rogue_script = format!(
        "#!/bin/sh\necho ran > '{}'\necho '{PROCESSOR}'\necho '{CARD}'\n",
        marker.display()
    );
    let rogue_archive = payload_of(rogue_script.as_bytes());
    fs::write(payloads.join("vulkan.tar.gz"), &rogue_archive).unwrap();

    // 1. An installer with no external Vulkan record neither offers
    //    nor probes the sibling vulkan.tar.gz archive.
    let offered = payload::carried_in(Some(&payloads), &[]);
    assert!(offered.is_empty());
    let vulkan = payload::beside(Some(&payloads), &[], "vulkan").unwrap();
    assert!(vulkan.is_none());
    let found = detect::look(&Env::default(), &offered, vulkan.as_ref()).unwrap();
    assert!(found.vulkan.is_none());
    assert!(!marker.exists(), "unlisted archive must not be executed");

    // 2. An installer expecting a known Vulkan archive rejects the
    //    changed archive before detect::probe can unpack or run it.
    let good_archive = payload_of(&aildb(&[PROCESSOR, CARD]));
    let good_sha = hex_sha256(&good_archive);
    let expected = [External {
        variant: "vulkan",
        sha256: &good_sha,
        bytes: good_archive.len() as u64,
    }];
    let err = payload::beside(Some(&payloads), &expected, "vulkan").unwrap_err();
    assert!(matches!(err, Error::Invalid(_)), "{err:?}");
    assert!(!marker.exists(), "tampered archive must not be executed");

    // 3. The matching archive is verified into memory and probed from
    //    those verified bytes even if the file on disk is swapped next.
    fs::write(payloads.join("vulkan.tar.gz"), &good_archive).unwrap();
    let verified = payload::beside(Some(&payloads), &expected, "vulkan")
        .unwrap()
        .unwrap();
    fs::write(payloads.join("vulkan.tar.gz"), &rogue_archive).unwrap();
    let found = detect::look(&Env::default(), &["vulkan"], Some(&verified)).unwrap();
    assert!(found.vulkan.unwrap().unwrap().iter().any(Device::is_card));
    assert!(
        !marker.exists(),
        "probe must use verified bytes, not re-read the modified file"
    );
}
