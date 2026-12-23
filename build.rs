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
    // The browser module is public. Rust panic locations can include absolute
    // source paths, including registry paths under a developer's home directory.
    let mut roots = Vec::new();
    let mut flags = Vec::new();
    for (name, replacement) in [
        ("HOME", "home"),
        ("USERPROFILE", "home"),
        ("CARGO_HOME", "cargo"),
        ("CARGO_MANIFEST_DIR", "thumper"),
        ("OUT_DIR", "out"),
    ] {
        println!("cargo:rerun-if-env-changed={name}");
        if let Ok(root) = env::var(name)
            && PathBuf::from(&root).is_absolute()
            && root.len() > 1
        {
            flags.push(format!("--remap-path-prefix={root}={replacement}"));
            roots.push(root);
        }
    }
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
        .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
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
    for asset in ["thumper_browser_bg.wasm", "thumper_browser.js"] {
        let bytes = fs::read(out.join(asset)).unwrap();
        for root in &roots {
            assert!(
                !bytes
                    .windows(root.len())
                    .any(|part| part == root.as_bytes()),
                "local build path detected in {asset}"
            );
        }
    }
    let js = out.join("thumper_browser.js");
    // Start the generated binding. No application logic lives in the loader.
    let mut loader = fs::read_to_string(&js).unwrap();
    loader.push_str("\nawait __wbg_init();\n");
    fs::write(js, loader).unwrap();
}
