mod panel;
use crate::engine::*;
use eframe::egui::*;
use std::{
    path::PathBuf,
    process::Command,
    sync::{atomic::Ordering, Arc},
    thread,
    time::Duration,
};

const GREEN: Color32 = Color32::from_rgb(6, 115, 98);
const INK: Color32 = Color32::from_rgb(24, 44, 58);
const MUTED: Color32 = Color32::from_rgb(84, 105, 121);
const PALE: Color32 = Color32::from_rgb(225, 244, 238);
const WHITE: Color32 = Color32::WHITE;
const BG: Color32 = Color32::from_rgb(244, 247, 249);
mod dialogs;
mod settings;
mod widgets;
use settings::{read, store, Network};
use widgets::{button, combo, edit, short};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Video,
    Audio,
    Transcript,
}
enum Output {
    Loaded(Arc<Info>),
    Saved(Vec<PathBuf>),
}
pub struct App {
    url: String,
    local: Option<PathBuf>,
    info: Option<Arc<Info>>,
    poster: Option<TextureHandle>,
    name: String,
    folder: PathBuf,
    mode: Mode,
    video: usize,
    audio: usize,
    quality: usize,
    extra: bool,
    txt: bool,
    lang: usize,
    model: usize,
    translate: bool,
    network: Network,
    draft: Network,
    dialog: usize,
    status: String,
    err: String,
    state: State,
    closing: bool,
    job: Option<thread::JoinHandle<anyhow::Result<Output>>>,
    logo: TextureHandle,
}
fn texture(context: &Context, data: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(data)
        .ok()?
        .thumbnail(400, 225)
        .to_rgba8();
    Some(context.load_texture(
        "art",
        ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], img.as_raw()),
        TextureOptions::LINEAR,
    ))
}
impl App {
    pub fn new(creation: &eframe::CreationContext) -> Self {
        let context = &creation.egui_ctx;
        let mut fonts = FontDefinitions::default();
        for (name, file) in [("Segoe", "segoeui.ttf"), ("Semi", "seguisb.ttf")] {
            if let Ok(data) = std::fs::read(
                PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))
                    .join("Fonts")
                    .join(file),
            ) {
                fonts
                    .font_data
                    .insert(name.into(), Arc::new(FontData::from_owned(data)));
                if name == "Segoe" {
                    fonts
                        .families
                        .get_mut(&FontFamily::Proportional)
                        .unwrap()
                        .insert(0, name.into());
                } else {
                    fonts
                        .families
                        .insert(FontFamily::Name("semi".into()), vec![name.into()]);
                }
            }
        }
        context.set_fonts(fonts);
        context.set_visuals(Visuals::light());
        context.style_mut(|style| {
            style.animation_time = 0.13;
            style.spacing.item_spacing = vec2(10., 10.);
            style.spacing.button_padding = vec2(10., 7.);
            style.spacing.interact_size.y = 29.;
            for text_style in [TextStyle::Button, TextStyle::Body] {
                style
                    .text_styles
                    .insert(text_style, FontId::proportional(15.));
            }
            style.visuals.override_text_color = Some(INK);
            style.visuals.panel_fill = BG;
            style.visuals.window_fill = WHITE;
            style.visuals.extreme_bg_color = WHITE;
            style.visuals.selection.bg_fill = PALE;
            style.visuals.selection.stroke = Stroke::new(1.3_f32, GREEN);
            style.visuals.widgets.inactive.weak_bg_fill = WHITE;
            style.visuals.widgets.inactive.bg_fill = WHITE;
            style.visuals.widgets.inactive.bg_stroke =
                Stroke::new(1.0_f32, Color32::from_rgb(200, 214, 220));
            style.visuals.widgets.hovered.weak_bg_fill = PALE;
            style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GREEN);
            for widget in [
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.active,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.open,
            ] {
                widget.corner_radius = CornerRadius::same(8);
                widget.expansion = 0.;
            }
        });
        let folder = read("folder");
        let model = MODELS
            .iter()
            .position(|model_name| *model_name == read("whisperModel"))
            .unwrap_or(1);
        Self {
            url: String::new(),
            local: None,
            info: None,
            poster: None,
            name: String::new(),
            folder: if folder.is_empty() {
                PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default())
                    .join("Downloads\\Sonora")
            } else {
                folder.into()
            },
            mode: Mode::Video,
            video: 0,
            audio: 1,
            quality: 0,
            extra: false,
            txt: false,
            lang: 0,
            model,
            translate: false,
            network: Network::default(),
            draft: Network::default(),
            dialog: 0,
            status: "Готово к работе".into(),
            err: String::new(),
            state: State::default(),
            closing: false,
            job: None,
            logo: texture(context, include_bytes!("../../Sonora.ico")).unwrap(),
        }
    }
    fn reset(&mut self) {
        self.local = None;
        self.info = None;
        self.poster = None;
        self.quality = 0;
        self.err.clear();
        self.status = "Готово к работе".into();
    }
    fn load(&mut self) {
        let url = self.url.trim().to_owned();
        self.reset();
        let Ok(proxy) = self.network.value() else {
            self.err = "Проверьте настройки прокси".into();
            return;
        };
        self.state = State::default();
        self.state.set("Получаю доступные форматы…", -1.);
        self.job = Some(thread::spawn(move || {
            inspect(&url, &proxy).map(Output::Loaded)
        }));
    }
    fn update_job(&mut self, context: &Context) {
        if let Some(job) = &self.job {
            if !job.is_finished() {
                context.request_repaint_after(Duration::from_millis(55));
                return;
            }
            let res = self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Ошибка фоновой операции")));
            if self.state.stop.load(Ordering::Relaxed) {
                self.status = "Остановлено".into();
                return;
            }
            match res {
                Ok(Output::Loaded(metadata)) => {
                    self.poster = texture(context, &metadata.poster);
                    self.info = Some(metadata);
                    self.quality = 0;
                    self.status = "Выберите параметры загрузки".into();
                }
                Ok(Output::Saved(files)) => {
                    self.status = format!(
                        "Сохранено файлов · {}    {}",
                        files.len(),
                        files[0].file_name().unwrap().to_string_lossy()
                    );
                }
                Err(error) => {
                    self.err = error.to_string();
                    self.status = "Не удалось завершить операцию".into();
                }
            }
        }
    }
    fn start(&mut self, parts: Vec<usize>, formats: Vec<String>, name: String) {
        self.err.clear();
        self.state = State::default();
        self.state.set("Подготовка…", -1.);
        let Ok(proxy) = self.network.value() else {
            self.err = "Проверьте настройки прокси".into();
            return;
        };
        let task = Task {
            info: self.info.clone(),
            local: self.local.clone(),
            parts,
            formats,
            name,
            folder: self.folder.clone(),
            lang: self.lang,
            model: self.model,
            translate: self.translate,
            proxy,
        };
        let state = self.state.clone();
        self.job = Some(thread::spawn(move || {
            export(task, state).map(Output::Saved)
        }));
    }
}
impl eframe::App for App {
    fn update(&mut self, context: &Context, _: &mut eframe::Frame) {
        self.update_job(context);
        let busy = self.job.is_some();
        if busy && context.input(|input| input.viewport().close_requested()) {
            self.state.stop.store(true, Ordering::Relaxed);
            context.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = true;
        }
        if self.closing && !busy {
            context.send_viewport_cmd(ViewportCommand::Close);
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(16))
            .show(context, |ui| {
                ui.add_enabled_ui(self.dialog == 0, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(Image::new(&self.logo).fit_to_exact_size(vec2(38., 38.)));
                        ui.label(
                            RichText::new("Sonora")
                                .font(FontId::new(24., FontFamily::Name("semi".into()))),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(
                                ui,
                                [
                                    "Сеть · Windows",
                                    "Сеть · SOCKS5",
                                    "Сеть · HTTP",
                                    "Сеть · HTTPS",
                                ][self.network.kind],
                                151.,
                                false,
                            )
                            .clicked()
                            {
                                self.draft = self.network.clone();
                                self.dialog = 2;
                            }
                            if button(
                                ui,
                                &format!("Whisper · {}", MODELS[self.model]),
                                155.,
                                false,
                            )
                            .clicked()
                            {
                                self.dialog = 1;
                            }
                        });
                    });
                    let (parts, formats, name) = Frame::new()
                        .fill(WHITE)
                        .corner_radius(14)
                        .inner_margin(16)
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(222, 230, 235)))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add_enabled_ui(!busy, |ui| self.panel(ui)).inner
                        })
                        .inner;
                    let (message, progress) = if busy {
                        self.state.progress_state.lock().unwrap().clone()
                    } else {
                        (self.status.clone(), 0.)
                    };
                    ui.add(
                        ProgressBar::new(progress.max(0.))
                            .fill(GREEN)
                            .desired_height(5.)
                            .animate(progress < 0.),
                    );
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [ui.available_width() - 334., 38.],
                            Label::new(RichText::new(&message).color(MUTED))
                                .truncate()
                                .halign(Align::Min),
                        )
                        .on_hover_text(message);
                        if button(ui, "Открыть папку", 148., false).clicked() {
                            let _ = std::fs::create_dir_all(&self.folder);
                            let _ = Command::new("explorer.exe").arg(&self.folder).spawn();
                        }
                        if busy {
                            if button(ui, "Остановить", 151., true).clicked() {
                                self.state.stop.store(true, Ordering::Relaxed);
                            }
                        } else if ui
                            .add_enabled_ui(self.local.is_some() || !parts.is_empty(), |ui| {
                                button(
                                    ui,
                                    if self.local.is_some() {
                                        "Сохранить"
                                    } else {
                                        "Скачать"
                                    },
                                    151.,
                                    true,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            self.start(parts, formats, name);
                        }
                    });
                    if !self.err.is_empty() {
                        ui.colored_label(Color32::DARK_RED, short(&self.err, 152))
                            .on_hover_text(&self.err);
                    }
                });
            });
        self.dialogs(context);
    }
}
pub fn launch() -> eframe::Result {
    let rgba = image::load_from_memory(include_bytes!("../../Sonora.ico"))
        .unwrap()
        .into_rgba8();
    let icon = IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    };
    let native = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([850., 640.])
            .with_min_inner_size([810., 630.]),
        ..Default::default()
    };
    eframe::run_native(
        "Sonora",
        native,
        Box::new(|creation| Ok(Box::new(App::new(creation)))),
    )
}
