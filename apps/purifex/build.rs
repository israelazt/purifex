//! How `purifex` and `purifexw` are linked.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // LOAD_LIBRARY_SEARCH_SYSTEM32 for the libraries the .exe imports, which Windows loads
        // before `main`: none is looked for next to the program, where any program of the user
        // can leave one. What is loaded later is covered by `harden_dll_search`.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
}
