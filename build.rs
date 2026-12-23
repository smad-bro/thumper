//! Build the small browser-only Rust crate and generate its WebAssembly loader.
use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=browser/src");
    println!("cargo:rerun-if-changed=browser/Cargo.toml");
    println!("cargo:rerun-if-changed=browser/Cargo.lock");
    if env::var("TARGET").unwrap() != "wasm32-unknown-unknown" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let target = out.join("browser-target");
    let status = Command::new(env::var_os("CARGO").unwrap())
        .args([
            "build",
            "--manifest-path",
            "browser/Cargo.toml",
            "--target",
            "wasm32-unknown-unknown",
            "--locked",
            "--release",
            "--target-dir",
        ])
        .arg(&target)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status()
        .unwrap();
    assert!(status.success(), "browser build failed");
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(target.join("wasm32-unknown-unknown/release/thumper_browser.wasm"))
        .web(true)
        .unwrap()
        .omit_default_module_path(false)
        .typescript(false)
        .generate(&out)
        .unwrap();
    let js = out.join("thumper_browser.js");
    // Start the generated binding. No application logic lives in the loader.
    let mut loader = fs::read_to_string(&js).unwrap();
    loader.push_str("\nawait __wbg_init();\n");
    fs::write(js, loader).unwrap();
}
