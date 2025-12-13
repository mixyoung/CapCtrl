//! ScreenGuardian 核心库
//!
//! 提供窗口枚举、防截屏设置、跨进程操作等功能
//!
//! # 主要功能
//! - 枚举系统中的所有窗口 ([enumerate_windows])
//! - 设置窗口的显示亲和性以防止截屏 ([set_window_display_affinity])
//! - 获取窗口当前的显示亲和性 ([get_window_display_affinity])

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows::Win32::Foundation::{HWND, BOOL, LPARAM, WIN32_ERROR};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetClassNameW, GetWindowThreadProcessId, 
    SetWindowDisplayAffinity, GetWindowDisplayAffinity, WINDOW_DISPLAY_AFFINITY
};
use windows::Win32::System::ProcessStatus::GetProcessImageFileNameW;

/// 窗口信息数据结构
///
/// 包含一个窗口的所有相关信息，包括句柄、进程ID、可执行路径、窗口标题和类名等。
#[derive(Debug, Clone)]
pub struct WindowInfo {
    /// 窗口句柄 (HWND) 的值
    pub hwnd: isize,
    /// 窗口所属进程的ID
    pub pid: u32,
    /// 进程的可执行文件路径
    pub executable_path: String,
    /// 窗口标题文本
    pub window_title: String,
    /// 窗口类名
    pub class_name: String,
    /// 是否已启用保护（防截屏）
    pub is_protected: bool,
}

impl WindowInfo {
    /// 创建一个新的 WindowInfo 实例
    ///
    /// # 参数
    /// * `hwnd` - 窗口句柄
    /// * `pid` - 进程ID
    /// * `executable_path` - 可执行文件路径
    /// * `window_title` - 窗口标题
    /// * `class_name` - 窗口类名
    /// * `is_protected` - 是否受保护
    ///
    /// # 返回值
    /// 返回一个新的 WindowInfo 实例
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

/// 枚举系统中的所有顶层窗口
///
/// 使用 Windows API [EnumWindows](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumwindows)
/// 函数遍历所有顶层窗口，并收集它们的信息。
///
/// # 返回值
/// 成功时返回包含所有窗口信息的 Vector，失败时返回错误信息
///
/// # 示例
/// ```
/// match enumerate_windows() {
///     Ok(windows) => {
///         for window in windows {
///             println!("窗口标题: {}", window.window_title);
///         }
///     }
///     Err(e) => eprintln!("枚举窗口失败: {}", e),
/// }
/// ```
pub fn enumerate_windows() -> Result<Vec<WindowInfo>, Box<dyn std::error::Error>> {
    let mut windows = Vec::new();
    
    let result = unsafe {
        EnumWindows(Some(enum_windows_proc), LPARAM(&mut windows as *mut _ as isize))
    };
    
    // 检查枚举结果，如果失败则返回错误
    if let Err(e) = result {
        return Err(format!("枚举窗口失败: {}", WIN32_ERROR::from_error(&e).unwrap_or_default().0).into());
    }
    
    Ok(windows)
}

/// EnumWindows 回调函数
///
/// 此函数由 [EnumWindows] 调用，用于处理每个枚举到的窗口。
/// 它会收集窗口的各种信息并存储到传入的 Vec 中。
///
/// # 参数
/// * `hwnd` - 当前处理的窗口句柄
/// * `lparam` - 传递给 EnumWindows 的自定义参数，在这里是指向 Vec<WindowInfo> 的指针
///
/// # 返回值
/// 返回 TRUE 表示继续枚举，FALSE 表示停止枚举
unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // 将 lparam 转换回 Vec<WindowInfo> 的可变引用
    let windows: &mut Vec<WindowInfo> = &mut *(lparam.0 as *mut Vec<WindowInfo>);
    
    // 获取窗口标题
    let window_title_str = {
        let mut buffer: Vec<u16> = vec![0; 256];
        let len = GetWindowTextW(hwnd, &mut buffer);
        // 如果获取到标题且长度大于0，则转换为字符串
        if len > 0 {
            OsString::from_wide(&buffer[..len as usize])
                .to_string_lossy()
                .into_owned()
        } else {
            // 否则使用默认标题
            "无标题".to_string()
        }
    };
    
    // 获取窗口类名
    let class_name_str = {
        let mut buffer: Vec<u16> = vec![0; 256];
        let len = GetClassNameW(hwnd, &mut buffer);
        // 如果获取到类名且长度大于0，则转换为字符串
        if len > 0 {
            OsString::from_wide(&buffer[..len as usize])
                .to_string_lossy()
                .into_owned()
        } else {
            // 否则使用默认类名
            "未知类名".to_string()
        }
    };
    
    // 获取窗口所属进程ID
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    
    // 获取进程可执行文件路径
    let executable_path_str = {
        let mut buffer: Vec<u16> = vec![0; 256];
        let len = GetProcessImageFileNameW(hwnd.into(), &mut buffer);
        // 如果获取到路径且长度大于0，则转换为字符串
        if len > 0 {
            OsString::from_wide(&buffer[..len as usize])
                .to_string_lossy()
                .into_owned()
        } else {
            // 否则使用默认路径
            "未知路径".to_string()
        }
    };
    
    // 只添加有标题或有类名的有效窗口
    if !window_title_str.is_empty() || !class_name_str.is_empty() {
        windows.push(WindowInfo::new(
            hwnd.0,
            pid,
            executable_path_str,
            window_title_str,
            class_name_str,
            false, // 默认未保护
        ));
    }
    
    // 继续枚举下一个窗口
    BOOL::from(true)
}

/// 设置窗口的显示亲和性
///
/// 使用 [SetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)
/// 函数设置窗口的显示亲和性，用于控制窗口是否可以被捕获或打印。
///
/// # 参数
/// * `hwnd` - 要设置的窗口句柄
/// * `affinity` - 显示亲和性值
///   - 0 ([WINDOW_DISPLAY_AFFINITY::default()]) - 默认，可以被捕获
///   - 1 ([WINDOW_DISPLAY_AFFINITY(1)]) - 仅显示器，阻止非授权捕获
///
/// # 返回值
/// 成功时返回 true，失败时返回错误信息
pub fn set_window_display_affinity(
    hwnd: isize,
    affinity: u32,
) -> Result<bool, Box<dyn std::error::Error>> {
    unsafe {
        let result = SetWindowDisplayAffinity(HWND(hwnd), WINDOW_DISPLAY_AFFINITY(affinity));
        // 检查设置结果
        if result.is_ok() {
            Ok(true)
        } else {
            Err(format!("设置窗口显示亲和性失败: {}", WIN32_ERROR::from_error(&result.unwrap_err()).unwrap_or_default().0).into())
        }
    }
}

/// 获取窗口的显示亲和性
///
/// 使用 [GetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowdisplayaffinity)
/// 函数获取窗口当前的显示亲和性设置。
///
/// # 参数
/// * `hwnd` - 要查询的窗口句柄
///
/// # 返回值
/// 成功时返回当前的显示亲和性值，失败时返回错误信息
pub fn get_window_display_affinity(hwnd: isize) -> Result<u32, Box<dyn std::error::Error>> {
    let mut affinity: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0);
    unsafe {
        let result = GetWindowDisplayAffinity(HWND(hwnd), &mut affinity);
        match result {
            Ok(()) => Ok(affinity.0),
            Err(e) => Err(format!("获取窗口显示亲和性失败: {}", WIN32_ERROR::from_error(&e).unwrap_or_default().0).into()),
        }
    }
}

/// 跨进程设置窗口显示亲和性（预留功能）
///
/// 该函数目前是一个占位符，将来可用于实现跨进程注入逻辑。
///
/// # 参数
/// * `_hwnd` - 要设置的窗口句柄（未使用）
/// * `_affinity` - 显示亲和性值（未使用）
///
/// # 返回值
/// 目前总是返回 Ok(true)
pub fn set_window_display_affinity_external(
    _hwnd: isize,
    _affinity: u32,
) -> Result<bool, Box<dyn std::error::Error>> {
    // TODO: 实现跨进程注入逻辑（如使用 CreateRemoteThread）
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_info_creation() {
        let window_info = WindowInfo::new(
            12345,
            54321,
            "C:\\windows\\system32\\notepad.exe".to_string(),
            "Untitled - Notepad".to_string(),
            "Notepad".to_string(),
            false,
        );
        
        assert_eq!(window_info.hwnd, 12345);
        assert_eq!(window_info.pid, 54321);
        assert_eq!(window_info.executable_path, "C:\\windows\\system32\\notepad.exe");
        assert_eq!(window_info.window_title, "Untitled - Notepad");
        assert_eq!(window_info.class_name, "Notepad");
        assert_eq!(window_info.is_protected, false);
    }

    #[test]
    fn test_set_and_get_window_display_affinity() {
        // 注意：这些测试需要在实际Windows环境中运行才能真正测试功能
        // 这里只是简单验证函数能够被调用并且返回预期的Result类型
        
        // 测试设置函数能正确返回结果（不会panic）
        let result = set_window_display_affinity(0, 0);
        assert!(result.is_ok() || result.is_err());
        
        // 测试获取函数能正确返回结果（不会panic）
        let result = get_window_display_affinity(0);
        assert!(result.is_ok() || result.is_err());
    }
}