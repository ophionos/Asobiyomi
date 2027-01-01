//! Compiles the parts of libarchive in vendor/, the same on a PC and on the Switch.
fn main() {
    let source = std::path::Path::new("../../vendor/libarchive");
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-changed=src");
    let mut build = cc::Build::new();
    build.include("src").include(source).define("HAVE_CONFIG_H", None).warnings(false);
    // liblzma-sys says where its headers are.
    build.include(std::env::var("DEP_LZMA_INCLUDE").expect("liblzma-sys"));
    for file in std::fs::read_dir(source).expect("vendor/libarchive").flatten() {
        if file.path().extension().is_some_and(|e| e == "c") {
            build.file(file.path());
        }
    }
    build.file("src/limit.c").compile("asobi_archive");
}
