#![windows_subsystem = "windows"]
mod engine;
mod ui;
fn main() -> eframe::Result {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == "--sonora-inspect")
    {
        if engine::worker().is_err() {
            std::process::exit(1);
        }
        return Ok(());
    }
    ui::launch()
}
