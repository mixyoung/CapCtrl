use clap::{Parser, Subcommand};
use std::str::FromStr;
use std::fs::File;
use std::io::Write;
use serde::{Serialize, Deserialize};

/// 解析HWND字符串为i64数值
fn parse_hwnd(hwnd_str: &str) -> Result<i64, String> {
    if hwnd_str.starts_with("0x") || hwnd_str.starts_with("0X") {
        i64::from_str_radix(hwnd_str.trim_start_matches("0x").trim_start_matches("0X"), 16)
            .map_err(|_| format!("无效的十六进制HWND值: {}", hwnd_str))
    } else {
        i64::from_str(hwnd_str)
            .map_err(|_| format!("无效的HWND值: {}", hwnd_str))
    }
}

/// 验证窗口参数的有效性
fn validate_window_params(hwnd: Option<&str>, pid: Option<u32>) -> Result<(), String> {
    if hwnd.is_none() && pid.is_none() {
        return Err("必须提供 HWND 或 PID 参数".to_string());
    }
    
    if let Some(hwnd_str) = hwnd {
        if hwnd_str.trim().is_empty() {
            return Err("HWND 不能为空".to_string());
        }
    }
    
    Ok(())
}

/// 配置文件数据结构
#[derive(Serialize, Deserialize)]
struct WindowProtectionConfig {
    windows: Vec<ProtectedWindow>,
    timestamp: String,
}

#[derive(Serialize, Deserialize)]
struct ProtectedWindow {
    hwnd: String,
    pid: u32,
    title: String,
    class_name: String,
    protected: bool,
}

/// 保存当前配置到文件
fn save_config_to_file(file_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    // 获取当前所有窗口信息
    let windows = screen_guardian_core::enumerate_windows()?;
    
    // 转换为配置格式
    let protected_windows: Vec<ProtectedWindow> = windows.into_iter().map(|w| {
        ProtectedWindow {
            hwnd: format!("0x{:X}", w.hwnd),
            pid: w.pid,
            title: w.window_title,
            class_name: w.class_name,
            protected: w.is_protected,
        }
    }).collect();
    
    let config = WindowProtectionConfig {
        windows: protected_windows,
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    
    // 序列化并保存到文件
    let json = serde_json::to_string_pretty(&config)?;
    let mut file = File::create(file_path)?;
    file.write_all(json.as_bytes())?;
    
    println!("配置已保存到: {}", file_path);
    Ok(())
}

/// ScreenGuardian CLI - 命令行界面的屏幕保护工具
///
/// 该工具允许用户通过命令行界面管理窗口的防截屏保护功能。
/// 支持列举窗口、设置保护状态和保存配置等功能。
#[derive(Parser)]
#[command(name = "screen-guardian-cli")]
#[command(author = "ScreenGuardian Team")]
#[command(version = "0.1.0")]
#[command(about = "Protect windows from screenshots and screen recording", long_about = None)]
struct Cli {
    /// 子命令选项
    #[command(subcommand)]
    command: Option<Commands>,
}

/// 支持的子命令枚举
#[derive(Subcommand)]
enum Commands {
    /// 列出所有窗口信息
    ///
    /// 该命令会枚举当前系统中的所有顶层窗口，并显示它们的详细信息。
    List {
        /// 显示额外详细信息
        #[arg(short, long)]
        verbose: bool,
    },
    /// 设置特定窗口的保护状态
    ///
    /// 通过指定窗口句柄(HWND)或进程ID(PID)来设置窗口的防截屏保护状态。
    Protect {
        /// 窗口句柄(HWND)，可以是十进制或十六进制格式（如 0x1234）
        #[arg(short, long)]
        hwnd: Option<String>,
        
        /// 进程ID，用于标识窗口所属的进程
        #[arg(short, long)]
        pid: Option<u32>,
        
        /// 启用或禁用保护，true表示启用保护，false表示禁用保护
        #[arg(short, long, default_value_t = true)]
        enable: bool,
    },
    /// 保存当前配置到文件
    ///
    /// 将当前的窗口保护配置保存到指定的配置文件中，便于后续加载和使用。
    SaveConfig {
        /// 配置文件路径，如果不指定则使用默认路径
        #[arg(short, long)]
        file: Option<String>,
    }
}

/// 程序入口点
///
/// 解析命令行参数并执行相应的操作。
fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Some(Commands::List { verbose }) => {
            if *verbose {
                println!("详细列出所有窗口...");
            } else {
                println!("列出所有窗口...");
            }

            // 调用核心库函数枚举所有窗口
            match screen_guardian_core::enumerate_windows() {
                Ok(windows) => {
                    // 遍历并打印所有窗口信息
                    for window in windows {
                        println!(
                            "标题: {}, 类名: {}, PID: {}, HWND: 0x{:X}, 可执行路径: {}",
                            window.window_title,
                            window.class_name,
                            window.pid,
                            window.hwnd,
                            window.executable_path
                        );
                    }
                }
                // 处理枚举窗口时发生的错误
                Err(e) => {
                    eprintln!("枚举窗口失败: {}", e);
                    std::process::exit(1);
                },
            }
        }
        Some(Commands::Protect { hwnd, pid, enable }) => {
            // 验证输入参数
            if let Err(e) = validate_window_params(hwnd.as_deref(), *pid) {
                eprintln!("参数验证失败: {}", e);
                std::process::exit(1);
            }
            
            println!("设置窗口保护状态:");
            if let Some(hwnd_val) = hwnd {
                println!("  HWND: {}", hwnd_val);
            }
            if let Some(pid_val) = pid {
                println!("  PID: {}", pid_val);
            }
            println!("  启用保护: {}", enable);

            // 解析HWND参数，支持十进制和十六进制格式
            let hwnd_i64 = match hwnd.as_deref() {
                Some(hwnd_str) => match parse_hwnd(hwnd_str) {
                    Ok(hwnd_val) => hwnd_val,
                    Err(e) => {
                        eprintln!("参数解析失败: {}", e);
                        std::process::exit(1);
                    }
                },
                None => 0, // 默认值
            };

            // 调用核心库函数设置窗口显示亲和性
            match screen_guardian_core::set_window_display_affinity(hwnd_i64 as isize, if *enable { 1 } else { 0 }) {
                Ok(true) => println!("保护状态设置成功"),
                Ok(false) => {
                    println!("保护状态设置失败");
                    std::process::exit(1);
                },
                Err(e) => {
                    eprintln!("设置保护状态时出错: {}", e);
                    std::process::exit(1);
                },
            }
        }
        Some(Commands::SaveConfig { file }) => {
            let file_path = file.as_deref().unwrap_or("screen_guardian_config.json");
            match save_config_to_file(file_path) {
                Ok(()) => println!("配置保存成功"),
                Err(e) => {
                    eprintln!("保存配置失败: {}", e);
                    std::process::exit(1);
                }
            }
        }
        // 如果没有提供任何命令，则显示帮助信息
        None => {
            println!("ScreenGuardian CLI");
            println!("使用 --help 查看可用命令");
        }
    }
}