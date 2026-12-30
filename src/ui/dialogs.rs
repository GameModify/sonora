use super::*;

const CONTENT_WIDTH: f32 = 452.;
fn sheet_size(network: bool) -> Vec2 {
    vec2(496., if network { 402. } else { 554. })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    Closed,
    Speech,
    Options,
    Network,
    Help,
}

#[derive(Default)]
pub(super) struct Preferences {
    pub(super) check: ProxyCheck,
    native_open: Option<Dialog>,
    drag_offset: Vec2,
    options_pos: Option<Pos2>,
    speech_pos: Option<Pos2>,
    network_pos: Option<Pos2>,
    model: usize,
    speech: SpeechOptions,
    notify: bool,
    translation: bool,
    pub(super) copied: bool,
}

#[derive(Default)]
pub(super) struct ProxyCheck {
    pending: Option<thread::JoinHandle<bool>>,
    result: Option<bool>,
}
impl ProxyCheck {
    fn draw(&mut self, ui: &mut Ui, origin: Pos2, proxy: &Network) {
        if self.pending.as_ref().is_some_and(|job| job.is_finished()) {
            self.result = self.pending.take().map(|job| job.join().unwrap_or(false));
        }
        let running = self.pending.is_some();
        let address = proxy.value();
        if action(
            ui,
            origin + vec2(247., 10.),
            166.,
            if running {
                "Проверка…"
            } else {
                "Проверить прокси"
            },
            false,
            !running && address.is_ok(),
        ) {
            if let Ok(url) = address {
                self.result = None;
                self.pending = Some(thread::spawn(move || check_proxy(&url).is_ok()));
            }
        }
        if self.pending.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }
}
fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}
fn label(ui: &Ui, position: Pos2, text: &str, color: Color32) {
    ui.painter().text(
        position,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(size(ui).min(17.)),
        color,
    );
}

fn surface(
    context: &Context,
    id: &str,
    origin: Pos2,
    size: Vec2,
    contents: impl FnOnce(&mut Ui, Pos2),
) {
    Area::new(Id::new(id))
        .order(Order::Foreground)
        .fixed_pos(origin)
        .default_size(size)
        .fade_in(false)
        .constrain(true)
        .show(context, |ui| {
            if ui.is_sizing_pass() {
                ui.ctx()
                    .request_discard("measure settings before presentation");
            }
            ui.set_min_size(size);
            let area = Rect::from_min_size(ui.min_rect().min, size);
            let shadow = Shadow {
                offset: [0, 7],
                blur: 26,
                spread: 1,
                color: Color32::from_black_alpha(36),
            };
            ui.painter().add(shadow.as_shape(area, 15));
            ui.painter().rect(
                area,
                15,
                WHITE,
                Stroke::new(1.0_f32, ui.visuals().widgets.inactive.bg_stroke.color),
                StrokeKind::Inside,
            );
            contents(ui, area.min + vec2(22., 0.));
        });
}
pub(super) fn close_button(ui: &mut Ui, center: Pos2) -> bool {
    let response = ui
        .interact(
            Rect::from_center_size(center, vec2(30., 30.)),
            ui.id().with("close"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.hovered() {
        ui.painter().circle_filled(center, 14., tint(ui));
    }
    for sign in [-1., 1.] {
        let delta = vec2(5., 5. * sign);
        ui.painter().line_segment(
            [center - delta, center + delta],
            Stroke::new(1.6_f32, MUTED),
        );
    }
    response.clicked()
}
fn action_label(ui: &Ui, caption: &str, font: FontId, color: Color32) -> Arc<Galley> {
    if caption != "Tahoma" {
        return ui.painter().layout_no_wrap(caption.to_owned(), font, color);
    }
    // Keep the Ta pair legible in both the regular and selected weights.
    let mut job = text::LayoutJob::default();
    let format = TextFormat {
        font_id: font,
        color,
        extra_letter_spacing: 0.45,
        ..Default::default()
    };
    job.append("T", 0., format.clone());
    job.append("ahoma", 0.7, format);
    ui.painter().layout_job(job)
}
fn action(
    ui: &mut Ui,
    origin: Pos2,
    width: f32,
    caption: &str,
    primary: bool,
    enabled: bool,
) -> bool {
    let area = Rect::from_min_size(origin, vec2(width, 37.));
    let response = ui.interact(
        area,
        ui.id().with(caption),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hover = appearance::motion(ui, response.id.with("hover"), enabled && response.hovered());
    let background = match (enabled, primary) {
        (false, _) => ui.visuals().panel_fill,
        (true, true) => accent(ui).lerp_to_gamma(INK, hover * 0.25),
        (true, false) => WHITE.lerp_to_gamma(tint(ui), hover),
    };
    let text = if !enabled {
        MUTED
    } else if primary {
        WHITE
    } else {
        INK
    };
    ui.painter().rect(
        area,
        8,
        background,
        Stroke::new(
            1.0_f32,
            if primary && enabled {
                background
            } else if enabled && response.hovered() {
                accent(ui)
            } else {
                ui.visuals().widgets.inactive.bg_stroke.color
            },
        ),
        StrokeKind::Inside,
    );
    let font = if primary {
        heading(size(ui).min(17.))
    } else {
        FontId::proportional(size(ui).min(17.))
    };
    let label = action_label(ui, caption, font, text);
    ui.painter()
        .galley(area.center() - label.size() * 0.5, label, text);
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn font_slider(ui: &mut Ui, origin: Pos2, value: &mut u8) {
    let area = Rect::from_center_size(origin + vec2(195., 0.), vec2(340., 38.));
    let mut response = ui
        .interact(area, ui.id().with("text-size"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let left = area.left() + 10.;
    let right = area.right() - 10.;
    let previous = *value;
    if let Some(pointer) = response.interact_pointer_pos() {
        *value = emath::remap_clamp(pointer.x, left..=right, 6.0..=20.0).round() as u8;
        response.request_focus();
    }
    if response.has_focus() {
        ui.input_mut(|input| {
            if input.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                *value = value.saturating_sub(1).max(6);
            }
            if input.consume_key(Modifiers::NONE, Key::ArrowRight) {
                *value = (*value + 1).min(20);
            }
            if input.consume_key(Modifiers::NONE, Key::Home) {
                *value = 6;
            }
            if input.consume_key(Modifiers::NONE, Key::End) {
                *value = 20;
            }
        });
    }
    if *value != previous {
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), *value as f64, "Размер текста"));
    let thumb = pos2(
        emath::remap(*value as f32, 6.0..=20.0, left..=right),
        origin.y,
    );
    let painter = ui.painter();
    painter.hline(
        left..=right,
        origin.y,
        Stroke::new(5.0_f32, ui.visuals().widgets.inactive.bg_stroke.color),
    );
    painter.hline(left..=thumb.x, origin.y, Stroke::new(5.0_f32, accent(ui)));
    if response.hovered() || response.has_focus() {
        painter.circle_filled(thumb, 14., accent(ui).linear_multiply(0.16));
    }
    painter.circle(thumb, 8., WHITE, Stroke::new(3.0_f32, accent(ui)));
    for (offset, caption) in [(7., "6"), (378., "20")] {
        painter.text(
            origin + vec2(offset, 0.),
            Align2::CENTER_CENTER,
            caption,
            FontId::proportional(14.),
            MUTED,
        );
    }
    let display = origin + vec2(428., 0.);
    painter.rect_filled(Rect::from_center_size(display, vec2(48., 34.)), 8, tint(ui));
    painter.text(
        display,
        Align2::CENTER_CENTER,
        value.to_string(),
        heading(16.),
        accent(ui),
    );
}
fn appearance_controls(ui: &mut Ui, origin: Pos2, style: &mut Appearance) {
    // Keep recovery controls readable even when the preview uses the smallest size.
    let control_size = size(ui).clamp(14., 17.);
    ui.style_mut()
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(control_size));
    label(ui, origin + vec2(0., 77.), "Шрифт", MUTED);
    for (index, name) in appearance::FONTS.iter().enumerate() {
        if action(
            ui,
            origin + vec2(index as f32 * 154., 94.),
            144.,
            name,
            style.font == index,
            true,
        ) {
            style.font = index;
        }
    }
    label(ui, origin + vec2(0., 153.), "Размер текста", MUTED);
    font_slider(ui, origin + vec2(0., 188.), &mut style.size);
    label(ui, origin + vec2(0., 229.), "Цветовая схема", MUTED);
    for (index, name) in appearance::THEMES.iter().enumerate() {
        if action(
            ui,
            origin + vec2(index as f32 * 154., 246.),
            144.,
            name,
            style.theme == index,
            true,
        ) {
            style.theme = index;
        }
    }
    switch(
        ui,
        origin + vec2(0., 293.),
        "Плавные переходы",
        &mut style.animations,
    );
    if action(
        ui,
        origin + vec2(0., 348.),
        159.,
        "По умолчанию",
        false,
        true,
    ) {
        *style = Appearance::default();
    }
}

fn switch(ui: &mut Ui, origin: Pos2, caption: &str, value: &mut bool) {
    let area = Rect::from_min_size(origin, vec2(CONTENT_WIDTH, 30.));
    let response = ui
        .interact(area, ui.id().with(caption), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
    }
    let amount = appearance::motion(ui, response.id, *value);
    let center = area.right_center() - vec2(20., 0.);
    if response.hovered() {
        ui.painter()
            .rect_filled(area.expand2(vec2(5., 0.)), 6, tint(ui));
    }
    ui.painter().rect_filled(
        Rect::from_center_size(center, vec2(40., 22.)),
        11,
        Color32::from_rgb(154, 170, 182).lerp_to_gamma(accent(ui), amount),
    );
    ui.painter()
        .circle_filled(center + vec2(-9. + 18. * amount, 0.), 8., WHITE);
    let mut font = TextStyle::Body.resolve(ui.style());
    let available = area.width() - 56.;
    loop {
        let format = TextFormat {
            font_id: font.clone(),
            color: INK,
            extra_letter_spacing: 0.35,
            ..Default::default()
        };
        let mut job = eframe::egui::text::LayoutJob::default();
        job.append(caption, 0., format);
        let text = ui.painter().layout_job(job);
        if text.size().x <= available || font.size <= 10. {
            ui.painter().galley(
                area.left_center() - vec2(0., text.size().y * 0.5),
                text,
                INK,
            );
            break;
        }
        font.size -= 0.5;
    }
}

impl Preferences {
    fn placement(&mut self, network: bool, options: bool) -> &mut Option<Pos2> {
        if options {
            &mut self.options_pos
        } else if network {
            &mut self.network_pos
        } else {
            &mut self.speech_pos
        }
    }
    fn speech_controls(&mut self, ui: &mut Ui, origin: Pos2, adapter: &str) {
        label(
            ui,
            origin + vec2(0., 77.),
            "Модель распознавания на этом компьютере",
            MUTED,
        );
        let descriptions = [
            ("Быстрая расшифровка", "78 МБ"),
            ("Баланс скорости и точности", "148 МБ"),
            ("Выше точность, дольше", "488 МБ"),
        ];
        for (index, (description, size)) in descriptions.iter().enumerate() {
            let area = Rect::from_min_size(
                origin + vec2(0., 98. + index as f32 * 52.),
                vec2(CONTENT_WIDTH, 44.),
            );
            let response = ui
                .interact(area, ui.id().with(index), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() {
                self.model = index;
            }
            let selected = index == self.model;
            let border = if selected {
                accent(ui)
            } else if response.hovered() {
                MUTED
            } else {
                ui.visuals().widgets.inactive.bg_stroke.color
            };
            let fill = if response.hovered() {
                tint(ui).lerp_to_gamma(accent(ui), 0.08)
            } else if selected {
                tint(ui)
            } else {
                WHITE
            };
            let painter = ui.painter();
            painter.rect(
                area,
                9,
                fill,
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
            let left = area.left_center();
            let radio = left + vec2(21., 0.);
            painter.circle(
                radio,
                7.,
                WHITE,
                Stroke::new(
                    1.5_f32,
                    if selected {
                        accent(ui)
                    } else {
                        Color32::from_gray(154)
                    },
                ),
            );
            if selected {
                painter.circle_filled(radio, 4., accent(ui));
            }
            painter.text(
                left + vec2(37., 0.),
                Align2::LEFT_CENTER,
                MODELS[index],
                heading(appearance::size(ui)),
                INK,
            );
            label(ui, left + vec2(104., 0.), description, MUTED);
            painter.text(
                area.right_center() - vec2(14., 0.),
                Align2::RIGHT_CENTER,
                *size,
                FontId::proportional(13.5),
                MUTED,
            );
        }
        switch(
            ui,
            origin + vec2(0., 262.),
            "Перевод с английского на русский",
            &mut self.translation,
        );
        switch(
            ui,
            origin + vec2(0., 297.),
            "Добавлять таймкоды в TXT и перевод",
            &mut self.speech.timestamps,
        );
        switch(
            ui,
            origin + vec2(0., 332.),
            "Поиск вариантов речи (медленнее)",
            &mut self.speech.quality,
        );
        switch(
            ui,
            origin + vec2(0., 367.),
            "Уведомление о завершении",
            &mut self.notify,
        );
        if action(
            ui,
            origin + vec2(0., 402.),
            169.,
            "Словарь перевода",
            false,
            true,
        ) {
            let path = glossary_path();
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(mut file) = std::fs::File::create_new(&path) {
                use std::io::Write;
                let _ = writeln!(file, "# Один термин на строку. Формат: оригинал=перевод");
            }
            let _ = Command::new("notepad.exe").arg(path).spawn();
        }
        let gpu = adapter.to_ascii_lowercase().contains("nvidia");
        for (index, device) in [Device::Auto, Device::Cpu, Device::Gpu].iter().enumerate() {
            if action(
                ui,
                origin + vec2(182. + index as f32 * 93., 402.),
                84.,
                device.label(),
                self.speech.device == *device,
                true,
            ) {
                self.speech.device = *device;
            }
        }
        let detail = match self.speech.device {
            Device::Cpu => "Распознавание на процессоре".to_owned(),
            _ if gpu => format!("Видеокарта   {}", short(adapter, 26)),
            _ => "Если CUDA недоступна, будет использован CPU".to_owned(),
        };
        label(ui, origin + vec2(0., 461.), &detail, MUTED);
    }
}
fn editor(
    ui: &mut Ui,
    position: Pos2,
    width: f32,
    title: &str,
    value: &mut String,
    password: bool,
) {
    label(ui, position + vec2(0., 10.), title, MUTED);
    let bounds = Rect::from_min_size(position + vec2(0., 26.), vec2(width, 38.));
    let response = ui.put(
        bounds,
        TextEdit::singleline(value)
            .id_salt(title)
            .password(password)
            .margin(Margin::symmetric(10, 8))
            .desired_width(width - 22.),
    );
    widgets::edit_menu(response, value, password);
}
impl App {
    pub(super) fn open_speech(&mut self) {
        self.preferences.speech = self.speech;
        self.preferences.notify = self.notify;
        self.preferences.model = self.model;
        self.preferences.translation = self.translate;
        self.dialog = Dialog::Speech;
    }
    fn network_controls(&mut self, ui: &mut Ui, origin: Pos2) {
        let proxy = &mut self.draft;
        let before = proxy.clone();
        label(ui, origin + vec2(0., 77.), "Способ подключения", MUTED);
        for (index, caption) in ["Windows", "SOCKS5", "HTTP", "HTTPS"].iter().enumerate() {
            let area =
                Rect::from_min_size(origin + vec2(index as f32 * 115., 98.), vec2(107., 37.));
            let response = ui
                .interact(area, ui.id().with(index), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() {
                proxy.kind = index;
                self.network_error.clear();
            }
            let selected = proxy.kind == index;
            let fill = if response.hovered() {
                tint(ui).lerp_to_gamma(accent(ui), 0.08)
            } else if selected {
                tint(ui)
            } else {
                WHITE
            };
            ui.painter().rect(
                area,
                8,
                fill,
                Stroke::new(
                    1.0_f32,
                    if selected || response.hovered() {
                        accent(ui)
                    } else {
                        ui.visuals().widgets.inactive.bg_stroke.color
                    },
                ),
                StrokeKind::Inside,
            );
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                *caption,
                heading(size(ui).min(17.)),
                if selected { accent(ui) } else { INK },
            );
        }
        if proxy.kind == 0 {
            ui.painter().text(
                origin + vec2(0., 167.),
                Align2::LEFT_CENTER,
                "Системная маршрутизация",
                heading(16.),
                INK,
            );
            label(
                ui,
                origin + vec2(0., 194.),
                "Sonora использует текущее подключение Windows.",
                MUTED,
            );
            label(
                ui,
                origin + vec2(0., 227.),
                "Для раздельного VPN добавьте Sonora.exe в список",
                MUTED,
            );
            label(
                ui,
                origin + vec2(0., 246.),
                "приложений вашего VPN-клиента.",
                MUTED,
            );
            if action(
                ui,
                origin + vec2(0., 271.),
                285.,
                if self.preferences.copied {
                    "Путь скопирован"
                } else {
                    "Копировать путь к Sonora.exe"
                },
                false,
                true,
            ) {
                if let Ok(path) = std::env::current_exe() {
                    ui.ctx().copy_text(path.display().to_string());
                    self.preferences.copied = true;
                }
            }
        } else {
            editor(
                ui,
                origin + vec2(0., 150.),
                325.,
                "Адрес сервера",
                &mut proxy.server,
                false,
            );
            editor(
                ui,
                origin + vec2(337., 150.),
                115.,
                "Порт",
                &mut proxy.port,
                false,
            );
            editor(
                ui,
                origin + vec2(0., 221.),
                220.,
                "Логин",
                &mut proxy.user,
                false,
            );
            editor(
                ui,
                origin + vec2(232., 221.),
                220.,
                "Пароль",
                &mut proxy.password,
                true,
            );
            switch(
                ui,
                origin + vec2(0., 293.),
                "Запомнить на этом компьютере",
                &mut proxy.remember,
            );
        }
        if *proxy != before {
            self.preferences.check = ProxyCheck::default();
        }
        if proxy.kind != 0 {
            self.preferences.check.draw(ui, origin, proxy);
        }
    }
    fn save_preferences(&mut self) -> bool {
        if self.dialog == Dialog::Options {
            self.appearance = self.preview_style;
            self.appearance.save();
            return true;
        }
        if self.dialog == Dialog::Speech {
            self.speech = self.preferences.speech;
            self.notify = self.preferences.notify;
            store("speechDevice", self.speech.device.label());
            for (key, value) in [
                ("timestamps", self.speech.timestamps),
                ("beamSearch", self.speech.quality),
                ("notify", self.notify),
            ] {
                store(key, if value { "1" } else { "0" });
            }
            self.model = self.preferences.model;
            store("whisperModel", MODELS[self.model]);
            self.translate = self.preferences.translation;
            if self.translate {
                self.lang = 2;
                self.txt = true;
            }
        } else {
            if vault::apply(&self.draft).is_err() {
                self.network_error = "Ошибка сохранения".into();
                return false;
            }
            self.network = if self.draft.kind == 0 {
                Network::default()
            } else {
                self.draft.clone()
            };
            self.blocked = false;
            if self.local.is_none() {
                self.reset();
            }
        }
        true
    }
    fn help(&mut self, context: &Context) {
        let size = vec2(365., 179.);
        let position = context.screen_rect().right_bottom() - size - vec2(33., 121.);
        let mut close = false;
        surface(context, "txt-help", position, size, |ui, origin| {
            ui.painter().text(
                origin + vec2(0., 25.),
                Align2::LEFT_CENTER,
                "Текст из записи",
                heading(17.),
                INK,
            );
            close = close_button(ui, origin + vec2(316., 25.));
            for (index, line) in [
                "Whisper распознаёт речь на компьютере.",
                "Выберите язык записи или «Авто».",
                "В папке сохранения появится файл .txt",
                "Таймкоды можно включить в настройках.",
            ]
            .iter()
            .enumerate()
            {
                label(ui, origin + vec2(0., 55. + index as f32 * 19.), line, MUTED);
            }
            if action(
                ui,
                origin + vec2(0., 131.),
                192.,
                "Настройки Whisper",
                false,
                true,
            ) {
                self.open_speech();
            }
            if ui.ctx().input(|input| {
                input.pointer.any_pressed()
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|point| !Rect::from_min_size(position, size).contains(point))
            }) {
                close = true;
            }
        });
        if close {
            self.dialog = Dialog::Closed;
        }
    }
    pub(super) fn dialogs(&mut self, context: &Context) {
        if self.dialog == Dialog::Closed {
            self.preferences.native_open = None;
            return;
        }
        if context.input(|input| input.key_pressed(Key::Escape)) {
            self.dismiss();
            return;
        }
        if self.dialog == Dialog::Help {
            self.help(context);
            return;
        }
        let network = self.dialog == Dialog::Network;
        let options = self.dialog == Dialog::Options;
        if context.embed_viewports() {
            self.sheet(context, network, false);
            return;
        }
        let title = if options {
            "Настройки"
        } else if network {
            "Подключение"
        } else {
            "Распознавание и перевод"
        };
        let opening = self.preferences.native_open != Some(self.dialog);
        let mut builder = ViewportBuilder::default()
            .with_visible(!opening)
            .with_icon(self.window_icon.clone())
            .with_title(title)
            .with_inner_size(sheet_size(network || options))
            .with_resizable(false)
            .with_decorations(false)
            .with_taskbar(false);
        if opening {
            self.preferences.native_open = Some(self.dialog);
            if let Some(parent) = context.input(|input| input.viewport().inner_rect) {
                builder =
                    builder.with_position(parent.center() - sheet_size(network || options) * 0.5);
            }
            context.request_repaint_of(ViewportId::ROOT);
        }
        let focus = !opening && context.input(|input| input.pointer.any_pressed());
        context.show_viewport_immediate(ViewportId::from_hash_of(title), builder, |child, _| {
            if focus {
                child.send_viewport_cmd(ViewportCommand::Focus);
            }
            child
                .layer_painter(LayerId::background())
                .rect_filled(child.screen_rect(), 0, WHITE);
            if child
                .input(|input| input.viewport().close_requested() || input.key_pressed(Key::Escape))
            {
                self.dismiss();
            } else {
                self.sheet(child, network, true);
            }
            if self.dialog == Dialog::Closed {
                child.request_repaint_of(ViewportId::ROOT);
            }
        });
    }
    fn dismiss(&mut self) {
        self.preferences.native_open = None;
        self.preview_style = self.appearance;
        self.dialog = Dialog::Closed;
        self.draft = Network::default();
        self.preferences.check = Default::default();
    }
    fn sheet(&mut self, context: &Context, network: bool, native: bool) {
        let options = self.dialog == Dialog::Options;
        let key = if options {
            "appearance-sheet"
        } else if network {
            "network-sheet"
        } else {
            "speech-sheet"
        };
        let bounds = context.screen_rect();
        let limit = |point: Pos2| {
            point.clamp(
                bounds.min + vec2(6., 6.),
                bounds.max - sheet_size(network || options) - vec2(6., 6.),
            )
        };
        let position = if native {
            bounds.min
        } else {
            limit(
                self.preferences
                    .placement(network, options)
                    .unwrap_or(bounds.center() - sheet_size(network || options) * 0.5),
            )
        };
        let mut close = false;
        context.memory_mut(|memory| {
            memory.set_modal_layer(LayerId::new(Order::Foreground, Id::new(key)))
        });
        surface(
            context,
            key,
            position,
            sheet_size(network || options),
            |ui, origin| {
                let header = Rect::from_min_size(
                    origin - vec2(22., 0.),
                    vec2(
                        if network && self.draft.kind != 0 {
                            265.
                        } else {
                            sheet_size(network || options).x - 54.
                        },
                        58.,
                    ),
                );
                let drag = ui
                    .interact(header, ui.id().with("drag"), Sense::drag())
                    .on_hover_cursor(CursorIcon::Grab);
                if native
                    && drag.is_pointer_button_down_on()
                    && context.input(|input| input.pointer.primary_pressed())
                {
                    context.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if !native && drag.drag_started() {
                    let pressed = context
                        .input(|input| input.pointer.press_origin())
                        .unwrap_or(position);
                    self.preferences.drag_offset = pressed - position;
                }
                if !native && drag.dragged() {
                    if let Some(pointer) = drag.interact_pointer_pos() {
                        *self.preferences.placement(network, options) =
                            Some(limit(pointer - self.preferences.drag_offset));
                    }
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    ui.ctx().request_repaint();
                }
                let title = if options {
                    "Настройки"
                } else if network {
                    "Подключение"
                } else {
                    "Распознавание и перевод"
                };
                ui.painter().text(
                    origin + vec2(0., 29.),
                    Align2::LEFT_CENTER,
                    title,
                    heading((size(ui) + 6.).clamp(19., 24.)),
                    INK,
                );
                close = close_button(ui, origin + vec2(446., 29.));
                let extra = if network || options { 0. } else { 152. };
                for offset in [57., 331. + extra] {
                    ui.painter().hline(
                        origin.x..=origin.x + CONTENT_WIDTH,
                        origin.y + offset,
                        Stroke::new(1.0_f32, ui.visuals().widgets.inactive.bg_stroke.color),
                    );
                }
                if options {
                    appearance_controls(ui, origin, &mut self.preview_style);
                } else if network {
                    self.network_controls(ui, origin);
                } else {
                    self.preferences.speech_controls(ui, origin, &self.adapter);
                }
                let valid = !network || self.draft.value().is_ok();
                if network {
                    let notice = if !self.network_error.is_empty() {
                        &self.network_error
                    } else if let Some(ok) = self.preferences.check.result {
                        if ok {
                            "YouTube доступен"
                        } else {
                            "Нет связи с YouTube"
                        }
                    } else if !valid && (self.draft.server.is_empty() || self.draft.port.is_empty())
                    {
                        "Введите адрес и порт"
                    } else if !valid {
                        "Проверьте данные"
                    } else if (self.draft.kind == 0 || !self.draft.remember)
                        && (self.network.remember || self.blocked)
                    {
                        "Прокси будет удалён"
                    } else if self.draft.kind == 1 {
                        "DNS через прокси"
                    } else {
                        ""
                    };
                    label(
                        ui,
                        origin + vec2(0., 366.),
                        notice,
                        if (!valid && !self.draft.server.is_empty() && !self.draft.port.is_empty())
                            || self.preferences.check.result == Some(false)
                            || !self.network_error.is_empty()
                        {
                            Color32::DARK_RED
                        } else {
                            MUTED
                        },
                    );
                }
                close |= action(
                    ui,
                    origin + vec2(215., 348. + extra),
                    102.,
                    "Отмена",
                    false,
                    true,
                );
                if action(
                    ui,
                    origin + vec2(327., 348. + extra),
                    125.,
                    "Применить",
                    true,
                    valid,
                ) {
                    close = self.save_preferences();
                }
            },
        );
        if close {
            self.dismiss();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn render(context: &Context, app: &mut App, events: Vec<Event>) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(850., 598.))),
            events,
            ..Default::default()
        };
        context.run(input, |context| app.dialogs(context))
    }
    fn button(pos: Pos2, pressed: bool) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    }
    fn click(context: &Context, app: &mut App, pos: Pos2) {
        for pressed in [true, false] {
            render(context, app, button(pos, pressed));
        }
    }
    fn setup() -> (Context, App) {
        let context = Context::default();
        let app = App::with_settings(
            &context,
            String::new(),
            "Base".into(),
            false,
            Network::default(),
        );
        (context, app)
    }
    #[test]
    fn network_sheet_stays_in_place_until_dragged() {
        let (context, mut app) = setup();
        app.dialog = Dialog::Network;
        let output = render(&context, &mut app, vec![]);
        assert!(output.shapes.len() > 10);
        let bounds =
            || context.memory(|memory| memory.area_rect(Id::new("network-sheet")).unwrap());
        let initial = bounds();
        for kind in [1, 2, 3, 0] {
            click(&context, &mut app, pos2(253. + 115. * kind as f32, 214.));
            render(&context, &mut app, vec![]);
            assert_eq!(app.draft.kind, kind);
            assert_eq!(bounds(), initial);
        }
        let start = pos2(360., 125.);
        let end = pos2(430., 160.);
        render(&context, &mut app, button(start, true));
        render(&context, &mut app, vec![Event::PointerMoved(end)]);
        render(&context, &mut app, button(end, false));
        assert_eq!(bounds().min, initial.min + (end - start));
        click(&context, &mut app, pos2(715., 162.));
        assert!(app.dialog == Dialog::Closed);
    }
    #[test]
    fn help_ignores_opening_release_and_closes_on_next_outside_press() {
        let (context, mut app) = setup();
        let outside = pos2(740., 510.);
        render(&context, &mut app, button(outside, true));
        app.dialog = Dialog::Help;
        render(&context, &mut app, button(outside, false));
        assert!(app.dialog == Dialog::Help);
        render(&context, &mut app, button(outside, true));
        assert!(app.dialog == Dialog::Closed);
    }
    #[test]
    fn help_opens_speech_and_cancel_discards_edits() {
        let (context, mut app) = setup();
        app.dialog = Dialog::Help;
        render(&context, &mut app, vec![]);
        click(&context, &mut app, pos2(540., 448.));
        assert!(app.dialog == Dialog::Speech);
        render(&context, &mut app, vec![]);
        click(&context, &mut app, pos2(330., 245.));
        click(&context, &mut app, pos2(630., 300.));
        assert_eq!(app.preferences.model, 2);
        assert!(app.preferences.translation);
        click(&context, &mut app, pos2(450., 542.));
        assert!(app.dialog == Dialog::Closed);
        assert_eq!(app.model, 1);
        assert!(!app.translate);
    }
    #[test]
    fn tahoma_caption_keeps_a_gap_and_fits_the_font_button() {
        for font in 0..appearance::FONTS.len() {
            let ctx = Context::default();
            Appearance {
                font,
                ..Appearance::default()
            }
            .apply(&ctx, true);
            let _ = ctx.run(RawInput::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    for size in [14., 17.] {
                        for face in [FontId::proportional(size), heading(size)] {
                            let text = action_label(ui, "Tahoma", face, INK);
                            let glyphs = &text.rows[0].glyphs;
                            assert_eq!(text.text(), "Tahoma");
                            assert!(glyphs[1].pos.x >= glyphs[0].size().x);
                            assert!(text.size().x < 132.);
                        }
                    }
                });
            });
        }
    }
    #[test]
    fn options_preview_is_reversible() {
        let (context, mut app) = setup();
        app.dialog = Dialog::Options;
        render(&context, &mut app, vec![]);
        click(&context, &mut app, pos2(270., 208.));
        click(&context, &mut app, pos2(485., 286.));
        click(&context, &mut app, pos2(425., 362.));
        click(&context, &mut app, pos2(630., 407.));
        assert_eq!(
            app.preview_style,
            Appearance {
                font: 0,
                size: 17,
                theme: 1,
                animations: false
            }
        );
        app.preview_style.apply(&context, true);
        render(&context, &mut app, vec![]);
        assert_eq!(context.style().text_styles[&TextStyle::Body].size, 17.);
        click(&context, &mut app, pos2(450., 466.));
        assert_eq!(app.preview_style, Appearance::default());
        assert!(app.dialog == Dialog::Closed);
    }
    #[test]
    fn font_size_range_and_reset() {
        let (context, mut app) = setup();
        assert_eq!(appearance::FONTS[app.appearance.font], "Segoe UI");
        assert_eq!(app.appearance.size, 14);
        assert_eq!(app.appearance.theme, 0);
        app.dialog = Dialog::Options;
        render(&context, &mut app, vec![]);
        for (x, expected) in [(230., 6), (558., 20), (417., 14), (229., 6)] {
            click(&context, &mut app, pos2(x, 286.));
            assert_eq!(app.preview_style.size, expected);
        }
        click(&context, &mut app, pos2(282., 464.));
        assert_eq!(app.preview_style, Appearance::default());
    }

    #[test]
    fn slider_drag_updates_the_preview() {
        let (context, mut app) = setup();
        app.dialog = Dialog::Options;
        render(&context, &mut app, vec![]);
        render(&context, &mut app, button(pos2(416., 286.), true));
        render(
            &context,
            &mut app,
            vec![Event::PointerMoved(pos2(558., 286.))],
        );
        assert_eq!(app.preview_style.size, 20);
        render(&context, &mut app, button(pos2(558., 286.), false));
        assert_eq!(app.appearance.size, 14);
    }

    #[test]
    fn motion_interpolates_and_can_be_disabled() {
        let context = Context::default();
        let mut amount = 0.;
        let mut render = |time, enabled, animate| {
            let _ = context.run(
                RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ui.style_mut().animation_time = if animate { 0.14 } else { 0. };
                        amount = appearance::motion(ui, Id::new("test-switch"), enabled);
                    });
                },
            );
            amount
        };
        assert_eq!(render(0., false, true), 0.);
        let halfway = render(0.06, true, true);
        assert!(halfway > 0. && halfway < 1.);
        assert_eq!(render(0.4, true, true), 1.);
        assert_eq!(render(0.41, false, false), 0.);
    }
}
