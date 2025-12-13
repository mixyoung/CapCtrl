//! ScreenGuardian 32位辅助程序
//!
//! 一个极简的命令行应用程序，设计用于被64位主程序调用，
//! 以便与32位进程进行交互。

use std::env;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WINDOW_DISPLAY_AFFINITY};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        // 这是一个辅助工具，除非出错，否则最好不要有任何输出。
        std::process::exit(1);
    }

    // 从第一个参数解析 HWND
    let hwnd_val = match args[1].parse::<isize>() {
        Ok(val) => val,
        Err(_) => {
            // 解析错误时静默退出。
            std::process::exit(1);
        }
    };

    // 从第二个参数解析亲和性值
    let affinity_val = match args[2].parse::<u32>() {
        Ok(val) => val,
        Err(_) => {
            std::process::exit(1);
        }
    };

    let hwnd = HWND(hwnd_val);
    let affinity = WINDOW_DISPLAY_AFFINITY(affinity_val);

    unsafe {
        // 调用 API。如果失败，则以非零代码退出。
        if let Err(_e) = SetWindowDisplayAffinity(hwnd, affinity) {
            std::process::exit(1);
        }
    }

    // 成功时，以代码 0 退出。
    std::process::exit(0);
}
