//! ScreenGuardian GUI - 图形界面版本的屏幕保护工具
//!
//! 基于 egui 和 eframe 构建的图形界面应用程序，
//! 允许用户通过直观的界面管理窗口的防截屏保护功能。

use eframe::egui;

/// 程序入口点
///
/// 初始化并运行 eframe 应用程序。
///
/// # 返回值
/// 如果应用程序成功运行则不返回，如果初始化失败则返回 Error。
fn main() -> Result<(), eframe::Error> {
    // 配置应用程序选项
    let options = eframe::NativeOptions {
        // 设置视口属性
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])      // 默认窗口大小
            .with_min_inner_size([300.0, 220.0]), // 最小窗口大小
        ..Default::default()
    };
    
    // 启动应用程序
    eframe::run_native(
        "ScreenGuardian GUI",           // 应用程序窗口标题
        options,                        // 配置选项
        Box::new(|cc| Box::new(MyApp::new(cc))), // 应用程序创建函数
    )
}

/// 应用程序主结构体
///
/// 包含应用程序的状态数据，如窗口列表和错误消息。
struct MyApp {
    /// 窗口信息列表
    windows_list: Vec<screen_guardian_core::WindowInfo>,
    /// 错误消息（如果有）
    error_message: Option<String>,
}

impl MyApp {
    /// 创建新的应用程序实例
    ///
    /// # 参数
    /// * `_cc` - eframe 创建上下文
    ///
    /// # 返回值
    /// 返回初始化后的 MyApp 实例
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self {
            windows_list: vec![],          // 初始化为空的窗口列表
            error_message: None,           // 初始化无错误消息
        };
        // 在初始化时尝试加载窗口列表
        app.refresh_windows();
        app
    }
    
    /// 刷新窗口列表
    ///
    /// 调用核心库函数重新枚举所有窗口，并更新内部状态。
    fn refresh_windows(&mut self) {
        match screen_guardian_core::enumerate_windows() {
            Ok(windows) => {
                self.windows_list = windows;
                self.error_message = None;
            }
            Err(e) => {
                self.error_message = Some(format!("无法获取窗口列表: {}", e));
                eprintln!("Error enumerating windows: {}", e);
            }
        }
    }
}

/// 实现 eframe::App trait
impl eframe::App for MyApp {
    /// 更新应用程序界面
    ///
    /// 每一帧都会调用此方法来更新和绘制用户界面。
    ///
    /// # 参数
    /// * `ctx` - egui 上下文
    /// * `_frame` - eframe 帧对象
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 创建中央面板作为主要内容区域
        egui::CentralPanel::default().show(ctx, |ui| {
            // 显示应用程序标题
            ui.heading("ScreenGuardian");
            
            // 显示错误消息（如果有）
            if let Some(error) = &self.error_message {
                ui.colored_label(egui::Color32::RED, error);
            }

            // 创建刷新按钮，点击时重新加载窗口列表
            if ui.button("刷新").clicked() {
                self.refresh_windows();
            }

            // 添加分隔线
            ui.separator();

            // 创建垂直滚动区域以容纳窗口列表
            egui::ScrollArea::vertical().show(ui, |ui| {
                // 使用网格布局展示窗口信息
                egui::Grid::new("windows_grid")
                    .num_columns(6)              // 6列网格
                    .spacing([10.0, 4.0])        // 设置间距
                    .striped(true)               // 启用条纹效果
                    .show(ui, |ui| {
                        // 表头
                        ui.label("保护");
                        ui.label("窗口标题");
                        ui.label("类名");
                        ui.label("可执行路径");
                        ui.label("PID");
                        ui.label("HWND");
                        ui.end_row();

                        // 显示窗口列表
                        for window in &mut self.windows_list {
                            // 显示保护状态复选框
                            ui.checkbox(&mut window.is_protected, "");
                            
                            // 应用保护按钮
                            if ui.button("应用保护").clicked() {
                                // 根据复选框状态确定亲和性值
                                let affinity = if window.is_protected { 1 } else { 0 };
                                // 调用核心库函数设置窗口显示亲和性
                                match screen_guardian_core::set_window_display_affinity(window.hwnd, affinity) {
                                    Ok(_) => {
                                        // 成功应用保护，可以添加通知或日志
                                    }
                                    Err(e) => {
                                        // 处理设置保护失败的情况
                                        eprintln!("Failed to set display affinity for window {}: {}", window.window_title, e);
                                        // 可以考虑更新UI显示错误信息
                                    }
                                }
                            }
                            
                            // 显示窗口各项信息
                            ui.label(&window.window_title);
                            ui.label(&window.class_name);
                            ui.label(&window.executable_path);
                            ui.label(window.pid.to_string());
                            ui.label(format!("0x{:X}", window.hwnd));
                            ui.end_row();
                        }
                        
                        // 如果没有窗口，显示提示信息
                        if self.windows_list.is_empty() {
                            ui.label("未找到窗口");
                            ui.end_row();
                        }
                    });
            });
        });
    }
}