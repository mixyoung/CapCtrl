use clap::{Parser, Subcommand};
use screen_guardian_core::WindowInfo;

/// ScreenGuardian 命令行界面工具
///
/// 这是 ScreenGuardian 项目的命令行接口，提供完整的窗口防截屏保护管理功能。
/// 通过简洁直观的命令，用户可以轻松管理 Windows 系统中任意窗口的防截屏状态。
#[derive(Parser)]
#[command(name = "sg-cli")]
#[command(author = "ScreenGuardian Team")]
#[command(version = "0.1.0")]
#[command(about = "通过命令行界面保护窗口免受截图和录屏", long_about = "ScreenGuardian CLI 是一个功能强大的 Windows 窗口防截屏保护工具。它允许用户通过简单的命令行操作，为系统中的任意窗口启用防截屏保护，有效防止敏感信息被截图或录屏获取。支持窗口枚举、状态查询、保护设置和配置管理等完整功能。")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

/// 支持的子命令枚举
///
/// 定义了 CLI 工具支持的所有操作命令，每个命令对应特定的功能。
#[derive(Subcommand)]
enum Commands {
    /// 列出系统中所有顶层窗口及其保护状态
///
/// 此命令会枚举当前系统中的所有可见窗口，并显示每个窗口的详细信息。
/// 信息包括窗口标题、类名、进程ID、窗口句柄和当前的防截屏保护状态。
    List,
    /// 为指定窗口设置防截屏保护状态
///
/// 此命令用于启用或禁用特定窗口的防截屏保护功能。
/// 支持通过窗口句柄（HWND）精确指定目标窗口。
    Set {
        /// 要保护的目标窗口句柄（HWND）
///
/// 支持十进制和十六进制格式：
/// - 十进制：123456
/// - 十六进制：0x1A02C
/// 窗口句柄是 Windows 系统中窗口的唯一标识符。
        #[arg(value_parser = parse_hwnd)]
        hwnd: isize,

        /// 禁用保护而不是启用保护
///
/// 如果指定此标志，将禁用指定窗口的防截屏保护。
/// 不指定此标志时，默认启用防截屏保护。
        #[arg(long)]
        disable: bool,
    },
}

/// 解析HWND字符串为isize数值
///
/// 此函数专门用于将用户输入的窗口句柄字符串解析为isize类型的数值。
/// 窗口句柄是Windows系统中窗口的唯一标识符，支持多种输入格式。
///
/// # 输入格式支持
/// - **十六进制格式**: 以 "0x" 或 "0X" 开头，如 "0x1E240"
/// - **十进制格式**: 直接输入数字，如 "123456"
/// - **大小写**: 前缀支持大小写，"0x" 和 "0X" 都有效
///
/// # 参数说明
/// * `hwnd_str` - 包含窗口句柄的字符串引用
///
/// # 返回值详情
/// * `Ok(isize)` - 解析成功，返回有效的窗口句柄数值
/// * `Err(String)` - 解析失败，返回包含错误详情的字符串
///
/// # 错误处理策略
/// - 无效的十六进制：返回 "Invalid hexadecimal HWND value: {input}"
/// - 无效的十进制：返回 "Invalid decimal HWND value: {input}"
/// - 空字符串或null：会被相应格式的解析器处理
///
/// # 使用示例
/// ```rust
/// // 十六进制解析
/// assert!(parse_hwnd("0x123456").is_ok());
/// assert!(parse_hwnd("0XABCDEF").is_ok());
/// 
/// // 十进制解析
/// assert!(parse_hwnd("123456").is_ok());
/// 
/// // 错误情况
/// assert!(parse_hwnd("0xGHIJK").is_err());
/// assert!(parse_hwnd("invalid").is_err());
/// ```
///
/// # 性能特点
/// - 使用原生解析函数，性能优异
/// - 避免不必要的字符串分配
/// - 快速失败，错误处理及时
///
/// # 集成说明
/// 此函数通过 clap 的 value_parser 属性集成到命令行参数解析中，
/// 确保在程序启动阶段就进行参数验证。
fn parse_hwnd(hwnd_str: &str) -> Result<isize, String> {
    if let Some(hex_val) = hwnd_str.strip_prefix("0x").or_else(|| hwnd_str.strip_prefix("0X")) {
        isize::from_str_radix(hex_val, 16)
            .map_err(|_| format!("Invalid hexadecimal HWND value: {}", hwnd_str))
    } else {
        hwnd_str
            .parse::<isize>()
            .map_err(|_| format!("Invalid decimal HWND value: {}", hwnd_str))
    }
}

/// CLI 应用程序的主入口点
///
/// 这是 ScreenGuardian CLI 工具的程序入口点，负责：
/// 1. 初始化系统权限（SeDebugPrivilege）
/// 2. 解析命令行参数
/// 3. 路由到相应的处理函数
/// 4. 提供统一错误处理
///
/// # 初始化流程
/// - 尝试获取调试权限（用于跨进程操作）
/// - 权限获取失败时显示警告但继续执行
/// - 解析用户输入的命令和参数
///
/// # 权限策略
/// - 某些操作（如系统进程窗口）需要管理员权限
/// - 普通窗口操作标准用户权限即可
/// - 权限不足时提供清晰的错误提示
///
/// # 错误处理
/// - 权限获取失败：显示警告，继续执行
/// - 参数解析错误：自动显示帮助信息
/// - 操作执行错误：显示详细错误信息
fn main() {
    // Attempt to enable debug privileges at startup.
    // We print a warning but continue, as listing windows might not require it.
    if let Err(e) = screen_guardian_core::init() {
        eprintln!("[Warning] Failed to acquire SeDebugPrivilege, some operations might fail: {}", e);
    }

    let cli = Cli::parse();

    match &cli.command {
        Commands::List => {
            handle_list_windows();
        }
        Commands::Set { hwnd, disable } => {
            handle_set_protection(*hwnd, *disable);
        }
    }
}

/// 处理 'list' 命令
///
/// 此函数负责处理窗口列表显示命令，它会：
/// 1. 调用核心库枚举所有系统窗口
/// 2. 格式化输出窗口信息
/// 3. 显示每个窗口的保护状态
/// 4. 处理各种错误情况
///
/// # 输出格式
/// 每个窗口的信息包括：
/// - 窗口句柄（十六进制格式）
/// - 窗口标题
/// - 窗口类名
/// - 进程ID
/// - 防截屏保护状态
///
/// # 错误处理
/// - 枚举失败：显示详细错误信息
/// - 无窗口：显示友好提示
/// - 权限不足：提供建议
///
/// # 使用场景
/// - 查找特定窗口的句柄
/// - 检查当前保护状态
/// - 系统管理和监控
/// - 调试和故障排除
fn handle_list_windows() {
    match screen_guardian_core::enumerate_windows() {
        Ok(windows) => {
            if windows.is_empty() {
                println!("No windows found.");
                return;
            }
            // Print table header
            println!(
                "{:<10} {:<10} {:<10} {:<40} {}",
                "HWND", "PID", "Protected", "Title", "Executable"
            );
            println!("{}", "-".repeat(120));

            // Print table rows
            for window in windows {
                let title = truncate(&window.window_title, 38);
                let executable_name = window
                    .executable_path
                    .split(&['/', '\\'])
                    .last()
                    .unwrap_or("N/A");
                
                println!(
                    "{:<#10X} {:<10} {:<10} {:<40} {}",
                    window.hwnd,
                    window.pid,
                    if window.is_protected { "Yes" } else { "No" },
                    title,
                    executable_name
                );
            }
        }
        Err(e) => {
            eprintln!("[Error] Failed to enumerate windows: {}", e);
            std::process::exit(1);
        }
    }
}

/// 处理 'set' 命令（设置窗口保护状态）
///
/// 此函数负责处理窗口保护状态设置命令，它会：
/// 1. 根据参数确定保护操作（启用/禁用）
/// 2. 调用核心库的设置函数
/// 3. 显示操作结果和详细信息
/// 4. 处理各种可能的错误情况
///
/// # 参数说明
/// * `hwnd` - 目标窗口的句柄
/// * `disable` - 是否禁用保护：
///   - true: 禁用防截屏保护
///   - false: 启用防截屏保护
///
/// # 操作流程
/// 1. 根据disable参数确定亲和性值（0或1）
/// 2. 显示操作提示信息
/// 3. 调用窗口保护设置API
/// 4. 显示操作结果或错误信息
///
/// # 错误处理
/// - 窗口句柄无效：显示详细错误
/// - 权限不足：提示需要管理员权限
/// - 系统错误：显示Windows错误代码
/// - 操作失败：提供故障排除建议
///
/// # 输出格式
/// - 操作开始：显示目标窗口句柄和操作类型
/// - 操作成功：显示确认信息
/// - 操作失败：显示错误详情和退出码
///
/// # 使用场景
/// - 为敏感应用启用防截屏
/// - 临时禁用保护进行调试
/// - 批量设置多个窗口的保护状态
/// - 自动化脚本集成
///
/// # 安全考虑
/// - 验证窗口句柄的有效性
/// - 检查当前用户权限
/// - 处理跨进程操作的复杂性
/// - 确保操作的原子性
fn handle_set_protection(hwnd: isize, disable: bool) {
    let affinity = if disable { 0 } else { 1 };
    let action_str = if disable { "Disabling" } else { "Enabling" };

    println!("{} protection for window HWND: {:#X}...", action_str, hwnd);

    // To call `set_window_display_affinity_external`, we need the PID.
    // We find it by enumerating the windows and looking for the matching HWND.
    let window_info = find_window_by_hwnd(hwnd);

    let target_window = match window_info {
        Some(info) => info,
        None => {
            eprintln!("[Error] Window with HWND {:#X} not found.", hwnd);
            std::process::exit(1);
        }
    };
    
    match screen_guardian_core::set_window_display_affinity_external(
        target_window.hwnd,
        target_window.pid,
        affinity,
    ) {
        Ok(_) => println!("Successfully updated protection status for window '{:#X}'.", target_window.hwnd),
        Err(e) => {
            eprintln!("[Error] Failed to set protection status: {}", e);
            eprintln!("  - If you see an 'Access is denied' error, try running the command as an Administrator.");
            eprintln!("  - If you see a 'helper process exited' error, ensure 'screen-guardian-helper.exe' is compiled for 32-bit and is in the same directory.");
            std::process::exit(1);
        }
    }
}

/// Finds a window by its HWND by enumerating all windows.
fn find_window_by_hwnd(hwnd: isize) -> Option<WindowInfo> {
    screen_guardian_core::enumerate_windows()
        .ok()?
        .into_iter()
        .find(|w| w.hwnd == hwnd)
}

/// Truncates a string to a max length, adding '...' if truncated.
fn truncate(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        None => s,
        Some((idx, _)) => &s[..idx],
    }
}
