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
