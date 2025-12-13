use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    // This build script only needs to run on Windows.
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }

    // Tell Cargo to re-run this script if the helper source changes.
    println!("cargo:rerun-if-changed=../screen-guardian-helper/src/main.rs");
    println!("cargo:rerun-if-changed=../screen-guardian-helper/Cargo.toml");

    // 1. Build the 32-bit helper executable.
    // We build it with the same profile (debug/release) as the main CLI build.
    let profile = env::var("PROFILE").unwrap();
    let status = Command::new("cargo")
        .arg("build")
        .arg("--package")
        .arg("screen-guardian-helper")
        .arg("--target")
        .arg("i686-pc-windows-msvc")
        .arg("--profile")
        .arg(&profile)
        .status()
        .expect("Failed to execute helper build command.");

    if !status.success() {
        panic!("Failed to build screen-guardian-helper. Make sure the 32-bit target is installed: `rustup target add i686-pc-windows-msvc`.");
    }

    // 2. Copy the compiled helper to the CLI's output directory.
    let workspace_root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .expect("Failed to get workspace root")
        .to_path_buf();
        
    let helper_source_path = workspace_root
        .join("target/i686-pc-windows-msvc")
        .join(&profile)
        .join("screen-guardian-helper.exe");

    // The CLI's executable will be in `target/{profile}/` at the workspace level.
    let cli_target_dir = workspace_root.join("target").join(&profile);
    let helper_dest_path = cli_target_dir.join("screen-guardian-helper.exe");

    if helper_source_path.exists() {
        fs::copy(&helper_source_path, &helper_dest_path)
            .expect("Failed to copy helper executable.");
    } else {
        // This might happen in some build environments; printing a warning is better than panic.
        eprintln!(
            "cargo:warning=Could not find compiled helper at: {}. Manual copy may be required.",
            helper_source_path.display()
        );
    }
}
