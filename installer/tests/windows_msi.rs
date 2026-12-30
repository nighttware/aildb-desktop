//! Checks for the Windows MSI staging package metadata, custom
//! action conditions, and ProductCode validation used during
//! staging cleanup.

use std::path::Path;

use aildb_installer::system;

#[test]
fn valid_product_code_accepts_canonical_guids_only() {
    assert!(system::valid_product_code(
        "{E4F9A21C-7C42-4B61-9A3E-8E3B5D9C41F0}"
    ));
    assert!(system::valid_product_code(
        "{01234567-89ab-cdef-0123-456789abcdef}"
    ));

    for bad in [
        "",
        "E4F9A21C-7C42-4B61-9A3E-8E3B5D9C41F0",
        "{E4F9A21C-7C42-4B61-9A3E-8E3B5D9C41F}",
        "{E4F9A21C-7C42-4B61-9A3E-8E3B5D9C41F00}",
        "{G4F9A21C-7C42-4B61-9A3E-8E3B5D9C41F0}",
        "{E4F9A21C_7C42-4B61-9A3E-8E3B5D9C41F0}",
        "{E4F9A21C-7C42-4B61-9A3E-8E3B5D9C41F0} /i evil.msi",
        "/i evil.msi",
    ] {
        assert!(!system::valid_product_code(bad), "should reject {bad:?}");
    }
}

#[test]
fn msi_wxs_allows_relaunch_and_records_cleanup_metadata() {
    let wxs_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("windows")
        .join("aildb-installer.wxs");
    let wxs = std::fs::read_to_string(&wxs_path).expect("aildb-installer.wxs is readable");

    // visible as a distinct setup entry so cancelling at Welcome
    // still leaves a user-accessible Repair / Uninstall path
    assert!(wxs.contains(r#"Name="aildb Setup""#));
    assert!(!wxs.contains("ARPSYSTEMCOMPONENT"));
    assert!(wxs.contains(r#"Id="ARPNOMODIFY""#));

    // records ProductCode and SetupDir so aildb-installer --uninstall
    // can remove the staging MSI cleanly
    assert!(wxs.contains(r#"Name="ProductCode" Type="string" Value="[ProductCode]""#));
    assert!(wxs.contains(r#"Name="SetupDir" Type="string" Value="[SETUPDIR]""#));

    // interactive installs, maintenance re-runs and the incoming
    // package of an interactive major upgrade launch setup, while
    // quiet installs (UILevel <= 2), removals (REMOVE) and removal of
    // the previous package during a major upgrade
    // (UPGRADINGPRODUCTCODE) stay excluded
    assert!(!wxs.contains("NOT Installed"));
    assert!(wxs.contains("NOT REMOVE"));
    assert!(wxs.contains("NOT UPGRADINGPRODUCTCODE"));
    assert!(wxs.contains("UILevel &gt; 2"));
}

/// Runs `tools/wxs.sh` for `template` and the directory `payloads`.
fn wxs(template: &Path, payloads: &Path) -> std::process::Output {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("tools")
        .join("wxs.sh");
    // the shell of Windows takes a path with the slashes of its own
    let slashes = |p: &Path| p.to_string_lossy().replace('\\', "/");
    std::process::Command::new("sh")
        .args([slashes(&script), slashes(template), slashes(payloads)])
        .output()
        .expect("sh is run")
}

#[test]
fn the_source_of_the_msi_has_each_payload_whatever_its_line_endings() {
    let dir = tempfile::tempdir().expect("a directory");
    let payloads = dir.path().join("payloads");
    std::fs::create_dir(&payloads).expect("a directory");
    let written = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("windows")
            .join("aildb-installer.wxs"),
    )
    .expect("aildb-installer.wxs is readable");
    let unix = written.replace("\r\n", "\n");
    let template = dir.path().join("template.wxs");

    // no archive: it is no installer
    std::fs::write(&template, &unix).expect("a file");
    assert!(!wxs(&template, &payloads).status.success());

    for variant in ["cpu", "vulkan"] {
        std::fs::write(payloads.join(format!("{variant}.tar.gz")), "x").expect("a file");
    }
    // as the checkout has it, and with the endings of each system
    for text in [written, unix.clone(), unix.replace('\n', "\r\n")] {
        std::fs::write(&template, text).expect("a file");
        let ran = wxs(&template, &payloads);
        let error = String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{error}");
        let made = String::from_utf8_lossy(&ran.stdout);
        for variant in ["cpu", "vulkan"] {
            assert!(
                made.contains(&format!("<File Id=\"Payload_{variant}\"")),
                "no {variant} in {made}"
            );
        }
        assert!(!made.contains("PAYLOAD_FILES"));
        assert!(made.trim_end().ends_with("</Wix>"));
    }

    // no line for them: neither is that
    std::fs::write(&template, unix.replace("<!-- PAYLOAD_FILES -->", "")).expect("a file");
    assert!(!wxs(&template, &payloads).status.success());
}
