#![windows_subsystem = "windows"]
mod engine;
mod ui;
fn main() -> eframe::Result {
    ui::launch()
}
