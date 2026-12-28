fn main() {
    winres::WindowsResource::new()
        .set_icon("Sonora.ico")
        .compile()
        .unwrap();
}
