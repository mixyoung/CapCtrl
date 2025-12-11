//! ScreenGuardian 核心库
//!
//! 提供窗口枚举、防截屏设置、跨进程操作等功能

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetClassNameW, GetWindowThreadProcessId};
use windows::Win32::System::Diagnostics::Debug::GetModuleFileNameW;
use windows::Win32::System::Memory::VirtualQueryEx;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

/// 窗口信息数据结构
#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub executable_path: String,
    pub window_title: String,
    pub class_name: String,
    pub is_protected: bool,
}

impl WindowInfo {
    pub fn new(
        hwnd: isize,
        pid: u32,
        executable_path: String,
        window_title: String,
        class_name: String,
        is_protected: bool,
    ) -> Self {
        Self {
            hwnd,
            pid,
            executable_path,
            window_title,
            class_name,
            is_protected,
        }
    }
}

/// 枚举系统窗口
pub fn enumerate_windows() -> Result<Vec<WindowInfo>, Box<dyn std::error::Error>> {
    let mut windows = Vec::new();
    unsafe {
        EnumWindows(Some(|hwnd, _| {
            let mut window_title: Vec<u16> = vec![0; 256];
            let mut class_name: Vec<u16> = vec![0; 256];
            let mut pid = 0;
            let mut executable_path: Vec<u16> = vec![0; 256];

            // 获取窗口标题
            GetWindowTextW(hwnd, window_title.as_mut_ptr(), 256);
            let window_title_str = String::from_utf16_lossy(&window_title);

            // 获取类名
            GetClassNameW(hwnd, class_name.as_mut_ptr(), 256);
            let class_name_str = String::from_utf16_lossy(&class_name);

            // 获取进程ID
            GetWindowThreadProcessId(hwnd, &mut pid);

            // 获取可执行路径
            if let Ok(handle) = GetModuleHandleW(None) {
                let mut buffer: Vec<u16> = vec![0; 256];
                GetModuleFileNameW(handle, buffer.as_mut_ptr(), 256);
                let executable_path_str = String::from_utf16_lossy(&buffer);
                executable_path = executable_path_str.into_bytes().into_iter().map(|b| b as u16).collect();
            }

            windows.push(WindowInfo::new(
                hwnd.0,
                pid,
                executable_path_str,
                window_title_str,
                class_name_str,
                false, // 默认未保护
            ));
            true
        }), None);
    }
    Ok(windows)
}

/// 设置窗口的显示亲和性
pub fn set_window_display_affinity(
    hwnd: isize,
    affinity: u32,
) -> Result<bool, Box<dyn std::error::Error>> {
    use windows::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity;
    unsafe {
        let result = SetWindowDisplayAffinity(HWND(hwnd), affinity);
        Ok(result != 0)
    }
}

/// 获取窗口的显示亲和性
pub fn get_window_display_affinity(hwnd: isize) -> Result<u32, Box<dyn std::error::Error>> {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowDisplayAffinity;
    unsafe {
        let result = GetWindowDisplayAffinity(HWND(hwnd));
        Ok(result)
    }
}

/// 跨进程设置窗口显示亲和性
pub fn set_window_display_affinity_external(
    hwnd: isize,
    affinity: u32,
) -> Result<bool, Box<dyn std::error::Error>> {
    // TODO: 实现跨进程注入逻辑（如使用 CreateRemoteThread）
    Ok(true)
}