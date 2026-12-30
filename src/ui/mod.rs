mod appearance;
mod covers;
mod desktop;
mod panel;
mod playlist;
use appearance::{accent, size, tint, Appearance};
use std::time::Instant;
mod vault;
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
const INK: Color32 = Color32::from_rgb(22, 26, 32);
const MUTED: Color32 = Color32::from_rgb(65, 72, 81);
const PALE: Color32 = Color32::from_rgb(225, 244, 238);
const WHITE: Color32 = Color32::WHITE;
const BG: Color32 = Color32::from_rgb(244, 247, 249);
mod dialogs;
use dialogs::{Dialog, Preferences};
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
    Playlist(Playlist),
    Batch(BatchResult),
    Loaded(Arc<Info>),
    Saved(Vec<PathBuf>),
}
pub struct App {
    appearance: Appearance,
    preview_style: Appearance,
    desktop: desktop::Desktop,
    speech: SpeechOptions,
    notify: bool,
    adapter: String,
    started: Instant,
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
    remember: bool,
    preferred: u32,
    selection: playlist::Selection,
    extra: bool,
    txt: bool,
    lang: usize,
    model: usize,
    translate: bool,
    network: Network,
    draft: Network,
    preview: Option<panel::Preview>,
    network_error: String,
    blocked: bool,
    dialog: Dialog,
    preferences: Preferences,
    status: String,
    err: String,
    state: State,
    closing: bool,
    job: Option<thread::JoinHandle<anyhow::Result<Output>>>,
    logo: TextureHandle,
    window_icon: Arc<IconData>,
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
fn icon_image(icon: &IconData) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba)
}
impl App {
    fn update_brand(&mut self, context: &Context, style: Appearance) {
        self.window_icon = Arc::new(style.icon());
        self.logo
            .set(icon_image(&self.window_icon), TextureOptions::LINEAR);
        context.send_viewport_cmd_to(
            ViewportId::ROOT,
            ViewportCommand::Icon(Some(self.window_icon.clone())),
        );
    }
    pub fn new(creation: &eframe::CreationContext) -> Self {
        let restored = vault::restore();
        let mut app = Self::with_settings(
            &creation.egui_ctx,
            read("folder"),
            read("whisperModel"),
            restored.is_err(),
            restored.unwrap_or_default(),
        );
        let appearance = Appearance::load();
        appearance.apply(&creation.egui_ctx, appearance.font != app.appearance.font);
        if appearance.theme != app.appearance.theme {
            app.update_brand(&creation.egui_ctx, appearance);
        }
        app.appearance = appearance;
        app.preview_style = appearance;
        app.desktop = desktop::Desktop::new(desktop::window(creation));
        app.adapter = creation
            .wgpu_render_state
            .as_ref()
            .map(|state| state.adapter.get_info().name)
            .unwrap_or_default();
        app.speech.device = match read("speechDevice").as_str() {
            "CPU" => Device::Cpu,
            "GPU" => Device::Gpu,
            _ => Device::Auto,
        };
        app.speech.timestamps = read("timestamps") == "1";
        app.speech.quality = read("beamSearch") == "1";
        app.remember = read("rememberQuality") == "1";
        if app.remember {
            app.preferred = read("videoHeight").parse().unwrap_or_default();
        }
        app.notify = read("notify") != "0";
        app
    }
    fn with_settings(
        context: &Context,
        folder: String,
        model_name: String,
        blocked: bool,
        network: Network,
    ) -> Self {
        context.set_visuals(Visuals::light());
        context.style_mut(|style| {
            style.animation_time = 0.10;
            style.visuals.text_cursor.blink = false;
            style.spacing.item_spacing = vec2(10., 10.);
            style.spacing.button_padding = vec2(10., 7.);
            style.spacing.interact_size.y = 29.;
            style.visuals.override_text_color = Some(INK);
            style.visuals.panel_fill = BG;
            style.visuals.window_fill = WHITE;
            style.visuals.extreme_bg_color = WHITE;
            style.visuals.widgets.inactive.weak_bg_fill = WHITE;
            style.visuals.widgets.inactive.bg_fill = WHITE;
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

        let appearance = Appearance::default();
        appearance.apply(context, true);
        let window_icon = Arc::new(appearance.icon());
        let model = MODELS
            .iter()
            .position(|candidate| *candidate == model_name)
            .unwrap_or(1);

        Self {
            appearance,
            preview_style: appearance,
            desktop: Default::default(),
            speech: SpeechOptions::default(),
            notify: true,
            adapter: String::new(),
            started: Instant::now(),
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
            remember: false,
            preferred: 0,
            selection: Default::default(),
            extra: false,
            txt: false,
            lang: 0,
            model,
            translate: false,
            network,
            preview: None,
            network_error: String::new(),
            blocked,
            draft: Network::default(),
            dialog: Dialog::Closed,
            preferences: Preferences::default(),
            status: String::new(),
            err: String::new(),
            state: State::default(),
            closing: false,
            job: None,
            logo: context.load_texture("brand", icon_image(&window_icon), TextureOptions::LINEAR),
            window_icon,
        }
    }
    fn reset(&mut self) {
        self.desktop.clear();
        self.selection = Default::default();
        self.local = None;
        self.info = None;
        self.poster = None;
        self.quality = 0;
        self.err.clear();
        self.status = String::new();
    }
    fn load(&mut self) {
        if self.blocked || self.job.is_some() {
            return;
        }
        let url = self.url.trim().to_owned();
        self.reset();
        match playlist_link(&url) {
            Some((link, true)) => self.selection.mixed = Some(link),
            Some((link, false)) => self.lookup(link, true),
            None => self.lookup(url, false),
        }
    }
    fn lookup(&mut self, url: String, playlist: bool) {
        let Ok(proxy) = self.network.value() else {
            self.err = "Проверьте настройки прокси".into();
            return;
        };
        self.state = State::default();
        self.started = Instant::now();
        self.desktop.watch(&mut self.state);
        self.state.set(
            if playlist {
                "Получаю список видео…"
            } else {
                "Получаю доступные форматы…"
            },
            -1.,
        );
        let state = self.state.clone();
        self.job = Some(self.desktop.wrap(self.state.clone(), self.notify, move || {
            if playlist {
                list(&url, &proxy, &state).map(Output::Playlist)
            } else {
                inspect(&url, &proxy, true, &state).map(Output::Loaded)
            }
        }));
    }
    fn update_job(&mut self, context: &Context) {
        if let Some(job) = &self.job {
            if !job.is_finished() {
                context.request_repaint_after(Duration::from_millis(125));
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
                    self.status.clear();
                    self.restore_quality();
                }
                Ok(Output::Playlist(catalog)) => {
                    self.selection.open(catalog, self.preferred);
                    self.status.clear();
                }
                Ok(Output::Batch(result)) => {
                    self.preview = None;
                    self.status = format!(
                        "Готово видео: {}   Файлов: {}",
                        result.completed,
                        result.files.len()
                    );
                    if !result.failed.is_empty() {
                        self.err = format!(
                            "Готово: {}   Пропущено: {}\n{}",
                            result.completed,
                            result.failed.len(),
                            result.failed.join("\n")
                        );
                    }
                }
                Ok(Output::Saved(files)) => {
                    self.preview = None;
                    self.status = format!(
                        "Сохранено ({})  {}",
                        files.len(),
                        files[0].file_name().unwrap().to_string_lossy()
                    );
                }
                Err(error) => {
                    self.err = if self.network.kind > 0
                        && self.local.is_none()
                        && !self.network.password.is_empty()
                        && error.to_string().contains("://")
                    {
                        "Ошибка при обращении к сети. Проверьте прокси и доступность ссылки.".into()
                    } else {
                        error.to_string()
                    };
                    self.status = "Не удалось завершить операцию".into();
                }
            }
        }
    }
    fn start(&mut self, parts: Vec<usize>, formats: Vec<String>, name: String) {
        self.err.clear();
        self.state = State::default();
        self.started = Instant::now();
        self.desktop.watch(&mut self.state);
        self.state.set("Подготовка…", -1.);
        let Ok(proxy) = self.network.value() else {
            self.err = "Проверьте настройки прокси".into();
            return;
        };
        let local = self.local.clone();
        let info = self.info.clone();
        let task = ExportOptions {
            speech: self.speech,
            formats,
            name,
            folder: self.folder.clone(),
            lang: self.lang,
            model: self.model,
            translate: self.translate,
        };
        let episodes: Vec<_> = self.selection.selected().cloned().collect();
        let limit = self.selection.limit;
        let state = self.state.clone();
        self.job = Some(self.desktop.wrap(self.state.clone(), self.notify, move || {
            if episodes.is_empty() {
                let source = if let Some(path) = &local {
                    Source::Local(path)
                } else {
                    Source::Remote {
                        info: info
                            .as_deref()
                            .ok_or_else(|| anyhow::anyhow!("Получите список форматов"))?,
                        parts: &parts,
                        proxy: &proxy,
                    }
                };
                export(source, &task, &state).map(Output::Saved)
            } else {
                batch(episodes, task, &proxy, limit, state).map(Output::Batch)
            }
        }));
    }
}
impl eframe::App for App {
    fn clear_color(&self, visuals: &Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
    fn update(&mut self, context: &Context, frame: &mut eframe::Frame) {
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
            .frame(
                Frame::new()
                    .fill(context.style().visuals.panel_fill)
                    .inner_margin(Margin {
                        left: 16,
                        right: 16,
                        top: 14,
                        bottom: 12,
                    }),
            )
            .show(context, |ui| {
                ui.scope(|ui| {
                    let excess = (size(ui) - 16.).max(0.);
                    ui.spacing_mut().item_spacing.y = 10. - excess * 0.25;
                    if self.selection.is_open()
                        || matches!(
                            self.dialog,
                            Dialog::Network | Dialog::Speech | Dialog::Options
                        )
                    {
                        ui.ctx().memory_mut(|memory| {
                            memory.set_modal_layer(LayerId::new(
                                Order::Foreground,
                                Id::new("settings-blocker"),
                            ))
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add(Image::new(&self.logo).fit_to_exact_size(vec2(38., 38.)));
                        ui.label(
                            RichText::new("Sonora")
                                .font(FontId::new(24., FontFamily::Name("semi".into()))),
                        );
                        if button(ui, "Настройки", 120., false).clicked() {
                            self.preview_style = self.appearance;
                            self.dialog = Dialog::Options;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_enabled_ui(!busy, |ui| {
                                let network_caption = if self.blocked {
                                    "Проверьте сеть"
                                } else {
                                    ["Сеть", "SOCKS5", "HTTP", "HTTPS"][self.network.kind]
                                };
                                let proxy_enabled = self.network.kind > 0 && !self.blocked;
                                let hint = if proxy_enabled {
                                    "Настройки и проверка прокси"
                                } else {
                                    "Настройки сети и прокси"
                                };
                                if widgets::network_button(ui, network_caption, proxy_enabled)
                                    .on_hover_text(hint)
                                    .clicked()
                                {
                                    self.draft = self.network.clone();
                                    if self.draft.kind == 0 {
                                        self.draft.remember = true;
                                    }
                                    self.network_error.clear();
                                    self.preferences.copied = false;
                                    self.preferences.check = Default::default();
                                    self.dialog = Dialog::Network;
                                }
                                if button(
                                    ui,
                                    &format!("Whisper {}", MODELS[self.model]),
                                    140.,
                                    false,
                                )
                                .clicked()
                                {
                                    self.open_speech();
                                }
                            });
                        });
                    });
                    let (parts, formats, name) = Frame::new()
                        .fill(WHITE)
                        .corner_radius(14)
                        .inner_margin(16)
                        .stroke(Stroke::new(1.0_f32, accent(ui).lerp_to_gamma(WHITE, 0.84)))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add_enabled_ui(!busy, |ui| self.panel(ui, frame)).inner
                        })
                        .inner;
                    let (message, progress) = if busy {
                        self.state.progress_state.lock().unwrap().clone()
                    } else {
                        (self.status.clone(), 0.)
                    };
                    let footer_top = ui.max_rect().bottom() - 38.;
                    if busy {
                        let track = Rect::from_min_size(
                            pos2(ui.min_rect().left(), footer_top - 10.),
                            vec2(ui.available_width(), 5.),
                        );
                        ui.painter().rect_filled(track, 3., tint(ui));
                        let active = if progress < 0. {
                            let fraction = (self.started.elapsed().as_secs_f32() * 0.55).fract();
                            Rect::from_min_size(
                                track.min + vec2(fraction * track.width() * 0.8, 0.),
                                vec2(track.width() * 0.2, 5.),
                            )
                        } else {
                            let shown = context.animate_value_with_time(
                                Id::new("job-bar"),
                                progress.clamp(0., 1.),
                                0.18,
                            );
                            Rect::from_min_size(track.min, vec2(track.width() * shown, 5.))
                        };
                        ui.painter().rect_filled(active, 3., accent(ui));
                        if progress < 0. {
                            context.request_repaint_after(Duration::from_millis(32));
                        }
                    }
                    ui.add_space((footer_top - ui.cursor().top()).max(0.));
                    let message = if busy {
                        let elapsed = self.started.elapsed().as_secs();
                        let percent = if progress >= 0. {
                            format!("{:.0}%   ", progress * 100.)
                        } else {
                            String::new()
                        };
                        format!(
                            "{percent}{message}   в работе {:02}:{:02}",
                            elapsed / 60,
                            elapsed % 60
                        )
                    } else {
                        message
                    };
                    ui.horizontal(|ui| {
                        let (notice, color) = if self.blocked && self.local.is_none() {
                            (
                                "Не удалось прочитать прокси. Откройте настройки сети.",
                                Color32::DARK_RED,
                            )
                        } else if !self.err.is_empty() {
                            (self.err.as_str(), Color32::DARK_RED)
                        } else {
                            (message.as_str(), INK)
                        };
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width() - if busy { 170. } else { 324. }, 38.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if !notice.is_empty() {
                                    ui.add(
                                        Label::new(
                                            RichText::new(
                                                notice.lines().next().unwrap_or_default(),
                                            )
                                            .size(if busy { 14. } else { 15. })
                                            .color(color),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(notice);
                                }
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if busy {
                                if button(
                                    ui,
                                    if self.state.stop.load(Ordering::Relaxed) {
                                        "Отмена…"
                                    } else {
                                        "Отменить"
                                    },
                                    151.,
                                    true,
                                )
                                .clicked()
                                {
                                    self.state.stop.store(true, Ordering::Relaxed);
                                }
                            } else if ui
                                .add_enabled_ui(
                                    self.local.is_some()
                                        || (!self.blocked
                                            && (!parts.is_empty()
                                                || self.selection.selected().next().is_some())),
                                    |ui| {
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
                                    },
                                )
                                .inner
                                .clicked()
                            {
                                self.start(parts, formats, name);
                            }
                            if !busy && button(ui, "Открыть папку", 148., false).clicked()
                            {
                                let _ = std::fs::create_dir_all(&self.folder);
                                let _ = Command::new("explorer.exe").arg(&self.folder).spawn();
                            }
                        });
                    });
                });
            });
        let before = self.preview_style;
        self.dialogs(context);
        self.playlist_dialog(context);
        if self.preview_style.theme != before.theme {
            self.update_brand(context, self.preview_style);
        }
        if self.preview_style != before {
            self.preview_style
                .apply(context, before.font != self.preview_style.font);
        }
    }
}
pub fn launch() -> eframe::Result {
    let icon = Appearance::load().icon();
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::default();
    setup.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
    let renderer = if std::env::args_os().any(|arg| arg == "--opengl") {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    };
    let native = eframe::NativeOptions {
        renderer,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: setup.into(),
            present_mode: eframe::wgpu::PresentMode::Fifo,
            ..Default::default()
        },
        vsync: true,
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([850., 612.])
            .with_min_inner_size([810., 612.]),
        ..Default::default()
    };
    let fallback = renderer == eframe::Renderer::Wgpu;
    let result = eframe::run_native(
        "Sonora",
        native,
        Box::new(|creation| Ok(Box::new(App::new(creation)))),
    );
    if fallback
        && result.is_err()
        && std::env::current_exe()
            .and_then(|path| Command::new(path).arg("--opengl").spawn())
            .is_ok()
    {
        return Ok(());
    }
    result
}
