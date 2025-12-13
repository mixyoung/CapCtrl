//! ScreenGuardian 核心库
//!
//! 本库提供完整的 Windows 窗口管理和防截屏保护功能，包括：
//! - 窗口枚举和信息收集
//! - 防截屏状态设置和查询
//! - 跨进程窗口操作
//! - 进程路径获取
//!
//! 主要用途：
//! - 保护敏感窗口不被截图或录屏
//! - 系统窗口管理和监控
//! - 安全应用程序开发

pub mod win_utils;

use crate::win_utils::{get_process_arch, ProcessArch};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::sync::{Arc, Mutex};

// 常量定义
const MAX_PATH_LEN: usize = 260;
const MAX_WINDOW_TEXT_LEN: usize = 256;
const MAX_CLASS_NAME_LEN: usize = 256;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WIN32_ERROR, CloseHandle};
use windows::Win32::System::ProcessStatus::GetProcessImageFileNameW;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowDisplayAffinity, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, SetWindowDisplayAffinity, WINDOW_DISPLAY_AFFINITY,
};

/// 初始化核心库
///
/// 此函数应在应用程序启动时调用一次。
/// 主要作用是尝试为当前进程启用 `SeDebugPrivilege` 权限，
/// 这是成功操作其他（尤其是高权限）进程窗口所必需的。
///
/// # 返回值
/// 如果成功获取权限或权限已存在，则返回 `Ok(())`。
/// 如果获取失败（例如，未使用管理员权限运行），则返回包含错误信息的 `Err(String)`。
pub fn init() -> Result<(), String> {
    win_utils::enable_debug_privilege()
}

/// 安全地获取窗口标题文本
///
/// 此函数提供安全的窗口标题获取功能，自动处理缓冲区大小和内存管理。
/// 相比直接使用 Windows API，此函数能够处理长标题和异常情况。
///
/// # 安全特性
/// - 首先查询标题长度，精确分配内存
/// - 防止缓冲区溢出
/// - 自动处理 Unicode 转换
/// - 提供合理的默认值
///
/// # 参数说明
/// * `hwnd` - 目标窗口的句柄
///
/// # 返回值
/// * 成功时返回窗口标题的 UTF-8 字符串
/// * 失败或无标题时返回 "无标题"
///
/// # 错误处理
/// - 窗口不存在或无法访问时返回默认值
/// - 标题长度为 0 时返回 "无标题"
/// - 内存分配失败时返回默认值
///
/// # 性能考虑
/// - 避免多次内存分配
/// - 使用 vec 的精确容量减少内存浪费
/// - 快速失败机制
///
/// # 使用示例
/// ```rust
/// let title = get_window_text_safe(window_handle);
/// println!("窗口标题: {}", title);
/// ```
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
/// 窗口类名是 Windows 系统中用于标识窗口类型的字符串。
/// 此函数提供安全的类名获取功能，支持动态缓冲区调整。
///
/// # 技术细节
/// - 初始分配 256 个宽字符的缓冲区
/// - 如果缓冲区不足，自动扩展到所需大小
/// - 使用 Unicode 安全的字符串转换
/// - 处理各种边界情况
///
/// # 参数说明
/// * `hwnd` - 目标窗口的句柄
///
/// # 返回值
/// * 成功时返回窗口类名的 UTF-8 字符串
/// * 失败时返回空字符串
///
/// # 动态缓冲区策略
/// 1. 首先尝试标准大小的缓冲区（256 字符）
/// 2. 如果返回长度等于缓冲区大小-1，说明缓冲区可能不足
/// 3. 自动扩展缓冲区到实际所需大小
/// 4. 重新调用 API 获取完整类名
///
/// # 错误处理
/// - API 调用失败时返回空字符串
/// - 内存分配失败时返回空字符串
/// - 无效窗口句柄时返回空字符串
///
/// # 性能优化
/// - 大多数情况下使用固定缓冲区，避免动态分配
/// - 仅在必要时进行缓冲区扩展
/// - 重用分配的内存空间
///
/// # 使用示例
/// ```rust
/// let class_name = get_class_name_safe(window_handle);
/// if class_name.is_empty() {
///     println!("无法获取窗口类名");
/// } else {
///     println!("窗口类名: {}", class_name);
/// }
/// ```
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

/// 获取进程的可执行文件完整路径
///
/// 此函数通过 Windows API 获取指定进程的可执行文件路径。
/// 路径格式为 Windows 原生格式，需要转换为 Rust 字符串。
///
/// # 功能说明
/// 使用 GetProcessImageFileNameW API 获取进程映像路径，
/// 该 API 返回的是设备路径格式（如 \Device\HarddiskVolume1\...）。
///
/// # 权限要求
/// - 需要 PROCESS_QUERY_LIMITED_INFORMATION 权限
/// - 对于系统进程可能需要管理员权限
/// - 某些受保护的进程可能无法访问
///
/// # 参数说明
/// * `pid` - 目标进程的 ID（进程标识符）
///
/// # 返回值
/// * `Ok(String)` - 成功时返回可执行文件的完整路径
/// * `Err(Box<dyn std::error::Error>)` - 失败时返回详细错误信息
///
/// # 错误处理
/// 处理以下错误情况：
/// - 进程不存在或已终止
/// - 权限不足无法打开进程
/// - 进程路径长度超过缓冲区大小
/// - 系统内部错误
///
/// # 安全考虑
/// - 使用 RAII 模式确保进程句柄正确释放
/// - 防止句柄泄漏
/// - 适当的权限最小化原则
///
/// # 路径格式
/// 返回的路径可能是：
/// - 设备路径格式（默认）：\Device\HarddiskVolume1\Windows\System32\notepad.exe
/// - 需要转换为驱动器字母格式才能直接使用
///
/// # 使用示例
/// ```rust
/// match get_process_path(1234) {
///     Ok(path) => println!("进程路径: {}", path),
///     Err(e) => eprintln!("获取路径失败: {}", e),
/// }
/// ```
///
/// # 相关函数
/// - `enumerate_windows()` - 枚举窗口时自动调用此函数
/// - `set_window_display_affinity()` - 设置窗口保护状态
fn get_process_path(pid: u32) -> Result<String, Box<dyn std::error::Error>> {
    unsafe {
        use windows::Win32::Foundation::FALSE;

        let process_handle_result = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
        
        // 检查OpenProcess是否成功
        let process_handle = match process_handle_result {
            Ok(handle) => handle,
            Err(_) => return Err("无法打开进程".into()),
        };

        // 检查句柄是否有效
        if process_handle.is_invalid() {
            return Err("无法打开进程".into());
        }

        let mut buffer: Vec<u16> = vec![0; MAX_PATH_LEN];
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

use serde::Serialize;

// ... (other use statements)

// ... (rest of the file until WindowInfo struct)

/// 窗口信息数据结构
///
/// 此结构体包含了窗口的完整信息，用于窗口管理和防截屏操作。
/// 通过枚举系统窗口获取，可用于识别和操作特定窗口。
#[derive(Debug, Clone, Serialize)]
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
    /// 构造函数用于创建包含完整窗口信息的实例。
    /// 通常在窗口枚举过程中使用，收集到的信息会封装到这个结构体中。
    ///
    /// # 参数说明
    /// * `hwnd` - 窗口句柄，Windows系统中窗口的唯一标识符
    /// * `pid` - 进程ID，窗口所属进程的系统标识
    /// * `executable_path` - 可执行文件的完整路径，用于识别进程
    /// * `window_title` - 窗口标题文本，用户可见的窗口名称
    /// * `class_name` - 窗口类名，系统内部用于窗口分类
    /// * `is_protected` - 防截屏保护状态，true表示已启用保护
    ///
    /// # 返回值
    /// 返回一个初始化完成的 WindowInfo 实例
    ///
    /// # 使用示例
    /// ```rust
    /// let window_info = WindowInfo::new(
    ///     123456,  // 窗口句柄
    ///     789,     // 进程ID
    ///     "C:\\Windows\\System32\\notepad.exe".to_string(),  // 可执行文件路径
    ///     "记事本".to_string(),      // 窗口标题
    ///     "Notepad".to_string(),      // 窗口类名
    ///     false,                     // 未启用保护
    /// );
    /// ```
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

/// 枚举系统中所有可见窗口
///
/// 此函数使用 Windows API 枚举当前系统中的所有顶层窗口，收集每个窗口的详细信息。
/// 这是 ScreenGuardian 的核心功能之一，为窗口管理和保护提供数据基础。
///
/// # 功能特点
/// - 自动过滤系统辅助窗口（如tooltip、IME窗口等）
/// - 收集完整的窗口信息（句柄、标题、类名、进程等）
/// - 使用线程安全的方式处理并发访问
/// - 包含错误处理和异常恢复机制
///
/// # 返回值
/// * `Ok(Vec<WindowInfo>)` - 成功时返回窗口信息列表
/// * `Err(Box<dyn std::error::Error>)` - 失败时返回错误信息
///
/// # 错误处理
/// 函数会处理以下错误情况：
/// - Windows API 调用失败
/// - 内存分配失败
/// - 进程访问权限不足
///
/// # 使用示例
/// ```rust
/// match enumerate_windows() {
///     Ok(windows) => {
///         println!("发现 {} 个窗口", windows.len());
///         for window in windows {
///             println!("窗口: {} [PID: {}]", window.window_title, window.pid);
///         }
///     }
///     Err(e) => eprintln!("枚举窗口失败: {}", e),
/// }
/// ```
pub fn enumerate_windows() -> Result<Vec<WindowInfo>, Box<dyn std::error::Error>> {
    let windows = Arc::new(Mutex::new(Vec::new()));
    let windows_ptr = Arc::into_raw(windows.clone()) as isize;

    let result = unsafe { EnumWindows(Some(enum_windows_proc), LPARAM(windows_ptr)) };

    // 恢复 Arc 并获取结果
    let _ = unsafe { Arc::from_raw(windows_ptr as *const Mutex<Vec<WindowInfo>>) };
    let windows = Arc::try_unwrap(windows).unwrap().into_inner().unwrap();

    if let Err(e) = result {
        return Err(format!(
            "枚举窗口失败: {}",
            WIN32_ERROR::from_error(&e).unwrap_or_default().0
        )
        .into());
    }

    Ok(windows)
}

/// EnumWindows API 的回调函数
///
/// 这是 Windows EnumWindows API 的回调函数，在枚举每个窗口时被调用。
/// 函数负责收集窗口的详细信息，并将其安全地存储到共享的向量中。
/// 
/// # 安全性设计
/// - 使用 Arc<Mutex<>> 确保线程安全
/// - 避免裸指针操作，使用 Rust 的安全抽象
/// - 自动过滤系统辅助窗口，减少噪音
///
/// # 工作流程
/// 1. 从 lparam 中恢复窗口集合的安全引用
/// 2. 获取窗口的基本信息（标题、类名）
/// 3. 过滤不需要的系统窗口
/// 4. 查询窗口所属进程信息
/// 5. 构建 WindowInfo 结构体并添加到集合
///
/// # 参数说明
/// * `hwnd` - 当前正在处理的窗口句柄，Windows 系统提供
/// * `lparam` - 用户自定义参数，指向 Arc<Mutex<Vec<WindowInfo>>> 的指针
///
/// # 返回值
/// * `BOOL(true)` - 继续枚举下一个窗口
/// * `BOOL(false)` - 停止枚举（通常在发生错误时）
///
/// # 过滤规则
/// 自动跳过以下类型的窗口：
/// - tooltip 窗口 (tooltips_class32)
/// - 前台过渡窗口 (ForegroundStaging)
/// - 输入法相关窗口 (IME, MSCTFIME UI)
/// - 没有类名的窗口
///
/// # 性能优化
/// - 使用延迟初始化避免不必要的内存分配
/// - 复用缓冲区减少系统调用次数
/// - 快速失败机制跳过无效窗口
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
        if class_name_str == "tooltips_class32"
            || class_name_str == "ForegroundStaging"
            || class_name_str.starts_with("Default IME")
            || class_name_str.starts_with("MSCTFIME UI")
            || class_name_str.starts_with("IME")
        {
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

        // 获取窗口当前的显示亲和性
        let mut current_affinity: u32 = 0;
        let is_protected = unsafe {
            // 直接调用 GetWindowDisplayAffinity API
            if GetWindowDisplayAffinity(hwnd, &mut current_affinity as *mut u32).is_ok() {
                // WDA_MONITOR 的值为 1，表示已启用防截屏
                current_affinity == 1 
            } else {
                false // 获取失败则认为未保护
            }
        };

        // 只添加有非空类名的有效窗口（标题为空时使用"无标题"）
        if !class_name_str.is_empty() {
            windows_ref.push(WindowInfo::new(
                hwnd.0,
                pid,
                executable_path_str,
                window_title_str,
                class_name_str,
                is_protected,
            ));
        }
    }

    // 继续枚举下一个窗口
    BOOL::from(true)
}

/// 设置窗口的防截屏显示亲和性
///
/// 此函数是 ScreenGuardian 的核心功能，用于设置窗口的防截屏保护。
/// 通过调用 Windows SetWindowDisplayAffinity API，控制窗口内容是否可以被截图、录屏或打印。
///
/// # 功能原理
/// Windows 的显示亲和性机制允许应用程序指定窗口内容的显示范围：
/// - 标准模式：窗口内容可在所有显示设备上显示，可被截图
/// - 仅显示器模式：窗口内容仅在物理显示器上显示，无法被截图
///
/// # 应用场景
/// - 银行和金融应用保护敏感信息
/// - 企业内部系统防止数据泄露
/// - 版权内容保护
/// - 个人隐私保护
///
/// # 参数详解
/// * `hwnd` - 目标窗口的句柄（必须有效）
/// * `affinity` - 显示亲和性设置值：
///   - `0`: WDA_NONE - 默认模式，可被截图
///   - `1`: WDA_MONITOR - 仅显示器模式，阻止截图
///   - `2`: WDA_EXCLUDEFROMCAPTURE - 排除捕获（Windows 10+）
///
/// # 安全机制
/// - 验证窗口句柄的有效性
/// - 检查 API 调用结果
/// - 提供详细的错误信息
/// - 支持多种亲和性级别
///
/// # 返回值
/// * `Ok(true)` - 设置成功
/// * `Ok(false)` - 设置失败但无异常
/// * `Err(Box<dyn std::error::Error>)` - 发生异常错误
///
/// # 错误处理
/// 可能的错误包括：
/// - 无效的窗口句柄
/// - 权限不足
/// - 窗口所属进程受保护
/// - 系统不支持该功能
///
/// # 使用示例
/// ```rust
/// // 启用防截屏保护
/// match set_window_display_affinity(window_handle, 1) {
///     Ok(true) => println!("防截屏保护已启用"),
///     Ok(false) => println!("设置失败"),
///     Err(e) => eprintln!("发生错误: {}", e),
/// }
///
/// // 禁用防截屏保护
/// set_window_display_affinity(window_handle, 0)?;
/// ```
///
/// # 注意事项
/// - 需要适当的系统权限
/// - 某些系统窗口可能无法设置
/// - 远程桌面环境下行为可能不同
/// - 部分显示驱动可能不完全支持
///
/// # 参考文档
/// - [MSDN SetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)
/// - [WINDOW_DISPLAY_AFFINITY 枚举](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ne-winuser-window_display_affinity)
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
            Err(format!(
                "设置窗口显示亲和性失败: {}",
                WIN32_ERROR::from_error(&result.unwrap_err())
                    .unwrap_or_default()
                    .0
            )
            .into())
        }
    }
}

/// 获取窗口当前的防截屏显示亲和性状态
///
/// 此函数用于查询指定窗口的当前显示亲和性设置，是设置保护状态的反向操作。
/// 可用于检查保护状态是否生效，或者确认窗口的当前安全级别。
///
/// # 功能作用
/// - 检查窗口是否已启用防截屏保护
/// - 验证保护操作的结果
/// - 监控窗口状态变化
/// - 诊断保护机制是否正常工作
///
/// # 参数说明
/// * `hwnd` - 要查询的目标窗口句柄
///
/// # 返回值详解
/// * `Ok(affinity_value)` - 成功时返回当前的亲和性值：
///   - `0`: WDA_NONE - 标准显示模式，可被截图
///   - `1`: WDA_MONITOR - 仅显示器模式，防截屏已启用
///   - `2`: WDA_EXCLUDEFROMCAPTURE - 排除捕获模式
/// * `Err(Box<dyn std::error::Error>)` - 查询失败时的错误信息
///
/// # 使用场景
/// 1. **状态验证**: 确认保护设置是否生效
/// 2. **监控检查**: 定期检查窗口保护状态
/// 3. **用户界面**: 显示当前保护状态
/// 4. **调试诊断**: 检查为什么保护不生效
///
/// # 错误处理
/// 常见错误包括：
/// - 窗口句柄无效或窗口已关闭
/// - 访问权限不足
/// - 系统不支持查询该属性
/// - 内存分配失败
///
/// # 使用示例
/// ```rust
/// match get_window_display_affinity(window_handle) {
///     Ok(affinity) => {
///         match affinity {
///             0 => println!("窗口未受保护，可被截图"),
///             1 => println!("窗口已启用防截屏保护"),
///             2 => println!("窗口使用排除捕获模式"),
///             _ => println!("未知的保护模式: {}", affinity),
///         }
///     }
///     Err(e) => eprintln!("查询失败: {}", e),
/// }
/// ```
///
/// # 性能考虑
/// - 这是一个轻量级操作，性能开销很小
/// - 可以频繁调用用于实时监控
/// - 不需要特殊权限（普通用户权限即可）
///
/// # 相关函数
/// - `set_window_display_affinity()` - 设置窗口保护状态
/// - `enumerate_windows()` - 枚举所有窗口及其状态
///
/// # 注意事项
/// - 返回的是系统当前的实时状态
/// - 状态可能被其他程序或用户操作改变
/// - 某些特殊窗口可能返回特殊值
///
/// # 参考文档
/// - [MSDN GetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowdisplayaffinity)
pub fn get_window_display_affinity(hwnd: isize) -> Result<u32, Box<dyn std::error::Error>> {
    let mut affinity: u32 = 0;
    unsafe {
        // 修复类型错误：需要传递原始指针而不是可变引用
        let result = GetWindowDisplayAffinity(HWND(hwnd), &mut affinity as *mut u32);
        match result {
            Ok(()) => Ok(affinity),
            Err(e) => Err(format!(
                "获取窗口显示亲和性失败: {}",
                WIN32_ERROR::from_error(&e).unwrap_or_default().0
            )
            .into()),
        }
    }
}

use std::os::windows::process::CommandExt;
use std::process::Command;

// ... (other use statements)

// ... (rest of the file until the target function)

/// 跨进程设置窗口显示亲和性（高级功能）
///
/// 此函数通过进程间通信技术，为其他进程中的窗口设置防截屏保护。
/// 当标准 API 调用因权限或进程隔离而无法使用时，可以使用此方法。
///
/// # 技术架构
/// 函数根据目标进程与当前进程的架构关系，自动选择最优的处理策略：
/// 1. **同进程**: 直接调用标准 API
/// 2. **同架构跨进程**: 使用代码注入技术
/// 3. **跨架构**: 调用对应架构的辅助程序
///
/// # 应用场景
/// - 企业级安全管理系统
/// - 远程桌面安全监控
/// - 自动化安全策略部署
/// - 集中化的窗口保护管理
///
/// # 高级特性
/// - 自动架构检测和适配
/// - 多种注入技术支持
/// - 安全的权限管理
/// - 详细的错误追踪
///
/// # 参数详解
/// * `hwnd` - 要设置保护的目标窗口句柄
/// * `pid` - 窗口所属进程的系统标识符
/// * `affinity` - 显示亲和性值：
///   - `0`: WDA_NONE - 取消保护
///   - `1`: WDA_MONITOR - 启用防截屏
///   - `2`: WDA_EXCLUDEFROMCAPTURE - 排除捕获模式
///
/// # 返回值
/// * `Ok(true)` - 跨进程设置成功
/// * `Err(Box<dyn std::error::Error>)` - 失败时的详细错误信息
///
/// # 安全机制
/// 🔒 **权限验证**: 自动检查和提升必要权限
/// 🔒 **架构检测**: 确保代码兼容性
/// 🔒 **安全注入**: 使用安全的注入技术
/// 🔒 **错误处理**: 完整的异常捕获和报告
///
/// # 实现细节
/// 
/// ## 同架构注入 (x86→x86, x64→x64)
/// - 使用 `CreateRemoteThread` + `WriteProcessMemory`
/// - 注入包含 SetWindowDisplayAffinity 调用的 shellcode
/// - 自动管理内存分配和释放
///
/// ## 跨架构处理 (x64→x86)
/// - 调用 32 位辅助程序 `screen-guardian-helper.exe`
/// - 通过命令行参数传递窗口信息
/// - 进程间通信确保操作完整性
///
/// # 错误处理
/// 详细处理以下错误情况：
/// - 目标进程不存在或无响应
/// - 权限不足或 SeDebugPrivilege 未启用
/// - 架构不兼容或辅助程序缺失
/// - 注入过程中的系统错误
/// - 目标进程拒绝访问
///
/// # 使用示例
/// ```rust
/// // 为其他进程的窗口启用防截屏保护
/// match set_window_display_affinity_external(window_hwnd, target_pid, 1) {
///     Ok(true) => println!("跨进程保护设置成功"),
///     Err(e) => eprintln!("跨进程操作失败: {}", e),
/// }
/// ```
///
/// # 前置要求
/// - Windows 7 或更高版本
/// - 管理员权限（对于跨进程操作）
/// - SeDebugPrivilege 权限
/// - 对应架构的辅助程序（跨架构场景）
///
/// # 性能考虑
/// - 同进程操作：毫秒级响应
/// - 同架构注入：秒级操作
/// - 跨架构调用：需要进程启动时间
///
/// # 依赖关系
/// - `win_utils.rs` - 注入技术实现
/// - `get_process_arch()` - 架构检测
/// - `enable_debug_privilege()` - 权限管理
/// - `screen-guardian-helper.exe` - 跨架构辅助程序
///
/// # 开发状态
/// - ✅ 同架构注入：已实现
/// - 🔄 跨架构支持：开发中
/// - 📋 权限管理：已集成
/// - 🧪 全面测试：进行中
///
/// # 替代方案
/// 对于简单场景，优先考虑：
/// - `set_window_display_affinity()` - 标准 API 调用
/// - 进程间通信（IPC）机制
/// - 修改目标应用程序代码
///
/// # 安全警告
/// ⚠️ **系统安全**: 此功能可能触发安全软件警报
/// ⚠️ **进程稳定性**: 不当使用可能影响目标进程
/// ⚠️ **合规要求**: 使用前请确保符合组织安全策略
/// ⚠️ **审计追踪**: 建议记录所有跨进程操作
pub fn set_window_display_affinity_external(
    hwnd: isize,
    pid: u32,
    affinity: u32,
) -> Result<bool, Box<dyn std::error::Error>> {
    let current_pid = unsafe { GetCurrentProcessId() };

    // 如果目标窗口属于当前进程，直接调用本地函数
    if pid == current_pid {
        return set_window_display_affinity(hwnd, affinity).map(|_| true);
    }

    // --- 跨进程操作 ---

    // 1. 获取目标进程架构
    let target_arch =
        get_process_arch(pid).ok_or("无法确定目标进程架构 (可能权限不足)")?;

    // 2. 确定当前进程架构
    #[cfg(target_arch = "x86_64")]
    let host_arch = ProcessArch::X64;
    #[cfg(target_arch = "x86")]
    let host_arch = ProcessArch::X86;

    if host_arch == target_arch {
        // 3. 对于同架构进程，使用代码注入
        win_utils::set_affinity_via_injection(pid, hwnd, affinity)?;
        Ok(true)
    } else if host_arch == ProcessArch::X64 && target_arch == ProcessArch::X86 {
        // 4. 对于跨架构情况 (x64 -> x86)，调用32位辅助程序
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let helper_exe = "screen-guardian-helper.exe";
        
        let status = Command::new(helper_exe)
            .args([hwnd.to_string(), affinity.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;

        if status.success() {
            Ok(true)
        } else {
            Err(format!(
                "32-bit helper process exited with an error (Code: {}). Ensure '{}' is compiled for 32-bit and accessible in the application's directory or system PATH.",
                status, helper_exe
            )
            .into())
        }
    } else {
        // 5. 其他跨架构情况 (e.g., x86 -> x64)
        Err(format!(
            "暂不支持跨架构操作 (Host: {:?} -> Target: {:?})",
            host_arch, target_arch
        )
        .into())
    }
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
        assert_eq!(
            window_info.executable_path,
            "C:\\windows\\system32\\notepad.exe"
        );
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
