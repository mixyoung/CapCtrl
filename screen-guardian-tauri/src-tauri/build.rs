use std::process::Command;

fn main() {
    // 此构建脚本的目的是在构建主 Tauri 应用程序之前，
    // 编译32位的辅助程序可执行文件。然后 Tauri 会将其捆绑。

    println!("cargo:rerun-if-changed=../../screen-guardian-helper/src/main.rs");
    println!("cargo:rerun-if-changed=../../screen-guardian-helper/Cargo.toml");
    
    let status = Command::new("cargo")
        .arg("build")
        .arg("--package")
        .arg("screen-guardian-helper")
        .arg("--target")
        .arg("i686-pc-windows-msvc")
        .arg("--release")
        .status()
        .expect("执行辅助程序构建命令失败。");

    if !status.success() {
        panic!("构建 screen-guardian-helper 失败。请确保已安装32位目标：`rustup target add i686-pc-windows-msvc`。");
    }

    // 让 Tauri 完成它的工作。
    tauri_build::build();
}