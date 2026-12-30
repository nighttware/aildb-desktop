//! The window icon and the Windows `.ico` / `.rc` assets shared by
//! `aildb-desktop` and `aildb-installer`.

#[test]
fn the_window_and_windows_icon_assets_are_valid() {
    assert!(aildb_desktop::window_icon().is_some());
    assert!(aildb_desktop::window_settings().icon.is_some());

    let rc = include_str!("../installer/assets/aildb.rc");
    assert!(rc.contains("aildb.ico"), "{rc}");

    let ico = include_bytes!("../installer/assets/aildb.ico");
    assert!(ico.len() > 6 + 16 * 4);
    assert_eq!(u16::from_le_bytes([ico[0], ico[1]]), 0);
    assert_eq!(u16::from_le_bytes([ico[2], ico[3]]), 1);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    assert_eq!(count, 4);

    let mut sizes = Vec::new();
    for i in 0..count {
        let base = 6 + i * 16;
        let w = if ico[base] == 0 {
            256
        } else {
            u32::from(ico[base])
        };
        let h = if ico[base + 1] == 0 {
            256
        } else {
            u32::from(ico[base + 1])
        };
        assert_eq!(w, h);
        let len = u32::from_le_bytes([ico[base + 8], ico[base + 9], ico[base + 10], ico[base + 11]])
            as usize;
        let off = u32::from_le_bytes([
            ico[base + 12],
            ico[base + 13],
            ico[base + 14],
            ico[base + 15],
        ]) as usize;
        let png = &ico[off..off + len];
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let pixels = aildb_desktop::work::pixels(png, 512).unwrap();
        assert_eq!((pixels.width, pixels.height), (w, h));
        sizes.push(w);
    }
    assert_eq!(sizes, [16, 32, 48, 256]);
}
