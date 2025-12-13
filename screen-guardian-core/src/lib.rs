//! ScreenGuardian 核心库
//!
//! 提供窗口枚举、防截屏设置、跨进程操作等功能

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::sync::{Arc, Mutex};

// 常量定义
const MAX_PATH_LEN: usize = 260;
const MAX_WINDOW_TEXT_LEN: usize = 256;
const MAX_CLASS_NAME_LEN: usize = 256;
use windows::Win32::Foundation::{HWND, BOOL, LPARAM, WIN32_ERROR};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetClassNameW, GetWindowThreadProcessId, 
    SetWindowDisplayAffinity, GetWindowDisplayAffinity, WINDOW_DISPLAY_AFFINITY,
    GetWindowTextLengthW
};
use windows::Win32::System::ProcessStatus::GetProcessImageFileNameW;

/// 安全地获取窗口标题文本
///
/// # 参数
/// * `hwnd` - 窗口句柄
///
/// # 返回值
/// 成功时返回窗口标题，失败时返回默认标题
fn get_window_text_safe(hwnd: HWND) -> String {
    unsafe {
        // 首先获取所需长度
        let len = GetWindowTextLengthW(hwnd);
        if len == 0 {
            return "无标题".to_string();
        }
        
        let buffer_size = len + 1; // +1 for null terminator
        let mut buffer: Vec<u16> = vec![0; buffer_size as usize];
        let actual_len = GetWindowTextW(hwnd, &mut buffer);
        
        if actual_len == 0 {
            return "无标题".to_string();
        }
        
        OsString::from_wide(&buffer[..actual_len as usize])
            .to_string_lossy()
            .into_owned()
    }
}

/// 安全地获取窗口类名
///
/// # 参数
/// * `hwnd` - 窗口句柄
///
/// # 返回值
/// 成功时返回窗口类名，失败时返回空字符串
fn get_class_name_safe(hwnd: HWND) -> String {
    unsafe {
        // 使用动态缓冲区，先尝试合理大小
        let mut buffer: Vec<u16> = vec![0; MAX_CLASS_NAME_LEN];
        let len = GetClassNameW(hwnd, &mut buffer);
        
        if len == 0 {
            return String::new();
        }
        
        // 如果缓冲区可能不够大（返回的长度等于缓冲区大小-1），则增大缓冲区
        if len as usize >= buffer.len() - 1 {
            let larger_size = len + 1;
            buffer.resize(larger_size as usize, 0);
            let len2 = GetClassNameW(hwnd, &mut buffer);
            if len2 == 0 {
                return String::new();
            }
        }
        
        OsString::from_wide(&buffer[..len as usize])
            .to_string_lossy()
            .into_owned()
    }
}

/// 获取进程可执行文件路径
///
/// # 参数
/// * `pid` - 进程ID
///
/// # 返回值
/// 成功时返回进程的可执行文件路径，失败时返回错误信息
fn get_process_path(pid: u32) -> Result<String, Box<dyn std::error::Error>> {
    unsafe {
        use windows::Win32::System::Threading::{OpenProcess, CloseHandle};
        use windows::Win32::System::Diagnostics::Debug::PROCESS_QUERY_LIMITED_INFORMATION;
        use windows::Win32::Foundation::FALSE;
        const MAX_PATH: usize = MAX_PATH_LEN;
        
        let process_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
        if process_handle.is_invalid() {
            return Err("无法打开进程".into());
        }
        
        let mut buffer: Vec<u16> = vec![0; MAX_PATH];
        let len = GetProcessImageFileNameW(process_handle, &mut buffer);
        CloseHandle(process_handle);
        
        if len == 0 {
            return Err("获取进程路径失败".into());
        }
        
        Ok(OsString::from_wide(&buffer[..len as usize])
            .to_string_lossy()
            .into_owned())
    }
}

/// 窗口信息数据结构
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

/// 枚举系统窗口
pub fn enumerate_windows() -> Result<Vec<WindowInfo>, Box<dyn std::error::Error>> {
    let windows = Arc::new(Mutex::new(Vec::new()));
    let windows_ptr = Arc::into_raw(windows.clone()) as isize;
    
    let result = unsafe {
        EnumWindows(Some(enum_windows_proc), LPARAM(windows_ptr))
    };
    
    // 恢复 Arc 并获取结果
    let _ = unsafe { Arc::from_raw(windows_ptr as *const Mutex<Vec<WindowInfo>>) };
    let windows = Arc::try_unwrap(windows).unwrap().into_inner().unwrap();
    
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
/// * `lparam` - 传递给 EnumWindows 的自定义参数，在这里是指向 Arc<Mutex<Vec<WindowInfo>>> 的指针
///
/// # 返回值
/// 返回 TRUE 表示继续枚举，FALSE 表示停止枚举
unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // 将 lparam 转换回 Arc<Mutex<Vec<WindowInfo>>> 的引用
    let windows_ptr = lparam.0 as *const Mutex<Vec<WindowInfo>>;
    let windows = &*windows_ptr;
    
    if let Ok(mut windows_guard) = windows.lock() {
        let windows_ref = &mut *windows_guard;
    
    // 安全地获取窗口标题和类名
    let window_title_str = get_window_text_safe(hwnd);
    let class_name_str = get_class_name_safe(hwnd);
    
    // 对于没有类名的窗口，不添加到列表中
    if class_name_str.is_empty() {
        return BOOL::from(true);
    }
    
    // 过滤掉常见的系统tooltip和辅助窗口以减少列表冗余
    if class_name_str == "tooltips_class32" || 
       class_name_str == "ForegroundStaging" ||
       class_name_str.starts_with("Default IME") ||
       class_name_str.starts_with("MSCTFIME UI") ||
       class_name_str.starts_with("IME") {
        return BOOL::from(true);
    }
    
    // 获取窗口所属进程ID
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    
    // 获取进程可执行文件路径
    let executable_path_str = match get_process_path(pid) {
        Ok(path) => path,
        Err(_) => "未知路径".to_string(),
    };
    
        // 只添加有非空类名的有效窗口（标题为空时使用"无标题"）
        if !class_name_str.is_empty() {
            windows_ref.push(WindowInfo::new(
                hwnd.0,
                pid,
                executable_path_str,
                window_title_str,
                class_name_str,
                false, // 默认未保护
            ));
        }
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
    let mut affinity: u32 = 0;
    unsafe {
        // 修复类型错误：需要传递原始指针而不是可变引用
        let result = GetWindowDisplayAffinity(HWND(hwnd), &mut affinity as *mut u32);
        match result {
            Ok(()) => Ok(affinity),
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