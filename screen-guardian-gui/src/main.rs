use eframe::egui;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([300.0, 220.0]),
        ..Default::default()
    };
    
    eframe::run_native(
        "ScreenGuardian GUI",
        options,
        Box::new(|cc| Ok(Box::new(MyApp::new(cc)))),
    )
}

struct MyApp {
    windows_list: Vec<screen_guardian_core::WindowInfo>,
}

impl MyApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            windows_list: vec![],
        }
    }
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("ScreenGuardian");

            if ui.button("刷新").clicked() {
                self.windows_list = screen_guardian_core::enumerate_windows()
                    .unwrap_or_else(|_| vec![]);
            }

            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("windows_grid")
                    .num_columns(6)
                    .spacing([10.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("保护");
                        ui.label("窗口标题");
                        ui.label("类名");
                        ui.label("可执行路径");
                        ui.label("PID");
                        ui.label("HWND");
                        ui.end_row();

                        for window in &self.windows_list {
                            if ui.checkbox(&mut window.is_protected, "").changed() {
                                // 更新保护状态
                                let success = screen_guardian_core::set_window_display_affinity(
                                    window.hwnd,
                                    if window.is_protected { 1 } else { 0 },
                                ).is_ok();
                                if !success {
                                    eprintln!("Failed to set display affinity for window: {}", window.window_title);
                                }
                            }
                            ui.label(&window.window_title);
                            ui.label(&window.class_name);
                            ui.label(&window.executable_path);
                            ui.label(window.pid.to_string());
                            ui.label(format!("0x{:X}", window.hwnd));
                            ui.end_row();
                        }
                    });
            });
        });
    }
}