mod app;
mod canvas;
mod dialogs;
mod icons;
mod theme;
mod ui_panels;

use app::DiagramsApp;

fn main() -> eframe::Result<()> {
    let initial_file = std::env::args().nth(1).map(std::path::PathBuf::from);

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Diagrams RS")
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([860.0, 560.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Diagrams RS",
        native_options,
        Box::new(move |cc| Ok(Box::new(DiagramsApp::new(cc, initial_file)))),
    )
}
