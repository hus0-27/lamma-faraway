use eframe::egui;
use lamma_design::{
    icons::{self, Icon},
    theme,
    tokens::color,
};
fn main() -> eframe::Result {
    eframe::run_native(
        "icons",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 760.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(A))
        }),
    )
}
struct A;
impl eframe::App for A {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(color::NIGHT))
            .show(ctx, |ui| {
                let all = [
                    Icon::Play,
                    Icon::Pause,
                    Icon::Back10,
                    Icon::Forward10,
                    Icon::Volume,
                    Icon::Mute,
                    Icon::Subtitles,
                    Icon::Sync,
                    Icon::React,
                    Icon::Chat,
                    Icon::Fullscreen,
                    Icon::ExitFullscreen,
                    Icon::Settings,
                    Icon::History,
                    Icon::Close,
                    Icon::Send,
                    Icon::Plus,
                    Icon::Film,
                    Icon::Leave,
                    Icon::Check,
                    Icon::Copy,
                ];
                for (i, ic) in all.iter().enumerate() {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(30.0 + (i % 7) as f32 * 170.0, 30.0 + (i / 7) as f32 * 170.0),
                        egui::vec2(120.0, 120.0),
                    );
                    ui.painter().rect_stroke(
                        r,
                        4.0,
                        egui::Stroke::new(1.0_f32, color::LINE),
                        egui::StrokeKind::Outside,
                    );
                    icons::paint(ui.painter(), r, *ic, color::WOOL);
                    icons::paint(
                        ui.painter(),
                        egui::Rect::from_min_size(
                            r.right_top() + egui::vec2(8.0, 0.0),
                            egui::vec2(20.0, 20.0),
                        ),
                        *ic,
                        color::WOOL,
                    );
                }
            });
    }
}
