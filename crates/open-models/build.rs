fn main() {
    // Prebuilt: see faster-enhancer/build.sh.
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rustc-link-search=native={here}/faster-enhancer");
    println!("cargo::rerun-if-changed=faster-enhancer/fe.lib");
}
