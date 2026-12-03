fn main() {
    println!("cargo:rerun-if-changed=src/platform/mimetism.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
        let manifest = root.join("src/platform/mimetism.manifest");
        println!("cargo:rustc-link-arg-bin=mimetism=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=mimetism=/MANIFESTINPUT:{}",
            manifest.display()
        );
    }
}
