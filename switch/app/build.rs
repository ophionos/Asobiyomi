fn main() {
    println!("cargo:rerun-if-changed=src/nx.c");
    println!("cargo:rerun-if-env-changed=ASOBI_CURL_LIBS");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("horizon") {
        return;
    }
    cc::Build::new().file("src/nx.c").warnings(true).cargo_metadata(false).compile("asobi_nx");
    let out = std::env::var("OUT_DIR").unwrap();
    println!("cargo:rustc-link-search=native={out}");
    // Whole: nothing names its constructor or the pthread_create wrapper.
    println!("cargo:rustc-link-lib=static:+whole-archive=asobi_nx");
    println!("cargo:rustc-link-arg=-Wl,--start-group");
    let libs = std::env::var("ASOBI_CURL_LIBS").expect("run switch/build.sh, which sets ASOBI_CURL_LIBS");
    for arg in libs.split_whitespace() {
        println!("cargo:rustc-link-arg={arg}");
    }
    println!("cargo:rustc-link-arg=-lnx");
    println!("cargo:rustc-link-arg=-Wl,--end-group");
}
