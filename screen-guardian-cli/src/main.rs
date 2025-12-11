use clap::{Parser, Subcommand};

/// ScreenGuardian CLI - 命令行界面的屏幕保护工具
#[derive(Parser)]
#[command(name = "screen-guardian-cli")]
#[command(author = "ScreenGuardian Team")]
#[command(version = "0.1.0")]
#[command(about = "Protect windows from screenshots and screen recording", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// 列出所有窗口
    List {
        /// 显示额外信息
        #[arg(short, long)]
        verbose: bool,
    },
    /// 设置特定窗口的保护状态
    Protect {
        /// 窗口句柄(HWND)
        #[arg(short, long)]
        hwnd: Option<String>,
        
        /// 进程ID
        #[arg(short, long)]
        pid: Option<u32>,
        
        /// 启用保护
        #[arg(short, long, default_value_t = true)]
        enable: bool,
    },
    /// 保存配置
    SaveConfig {
        /// 配置文件路径
        #[arg(short, long)]
        file: Option<String>,
    }
}

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Some(Commands::List { verbose }) => {
            if *verbose {
                println!("详细列出所有窗口...");
            } else {
                println!("列出所有窗口...");
            }

            match screen_guardian_core::enumerate_windows() {
                Ok(windows) => {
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
                Err(e) => eprintln!("枚举窗口失败: {}", e),
            }
        }
        Some(Commands::Protect { hwnd, pid, enable }) => {
            println!("设置窗口保护状态:");
            if let Some(hwnd_val) = hwnd {
                println!("  HWND: {}", hwnd_val);
            }
            if let Some(pid_val) = pid {
                println!("  PID: {}", pid_val);
            }
            println!("  启用保护: {}", enable);

            let hwnd_i64 = if let Some(hwnd_str) = hwnd {
                i64::from_str_radix(hwnd_str.trim_start_matches("0x"), 16).unwrap_or(0)
            } else {
                0
            };

            match screen_guardian_core::set_window_display_affinity(hwnd_i64 as isize, if *enable { 1 } else { 0 }) {
                Ok(true) => println!("保护状态设置成功"),
                Ok(false) => println!("保护状态设置失败"),
                Err(e) => eprintln!("设置保护状态时出错: {}", e),
            }
        }
        Some(Commands::SaveConfig { file }) => {
            if let Some(file_path) = file {
                println!("保存配置到: {}", file_path);
                // TODO: 实现配置保存逻辑
            } else {
                println!("保存配置到默认位置");
                // TODO: 实现默认配置保存逻辑
            }
        }
        None => {
            println!("ScreenGuardian CLI");
            println!("使用 --help 查看可用命令");
        }
    }
}