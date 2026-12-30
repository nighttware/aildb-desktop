//! The executable asks for no library that Windows does not have: the
//! runtime of Visual C++ is linked into it (`.cargo/config.toml`), and
//! a machine without the package of it runs the program.
#![cfg(windows)]

#[test]
fn the_runtime_of_visual_cpp_is_in_the_executable() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_aildb-installer")).unwrap();
    let program = program.to_ascii_lowercase();
    // the import table has the name of a library as it is
    for library in ["vcruntime140", "msvcp140"] {
        assert!(
            !program
                .windows(library.len())
                .any(|at| at == library.as_bytes()),
            "it asks for {library}"
        );
    }
}
