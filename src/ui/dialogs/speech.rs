use super::*;
impl Preferences {
    pub(super) fn speech_controls(&mut self, ui: &mut Ui, origin: Pos2, adapter: &str) {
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
impl App {
    pub(in crate::ui) fn open_speech(&mut self) {
        self.preferences.speech = self.speech;
        self.preferences.notify = self.notify;
        self.preferences.model = self.model;
        self.preferences.translation = self.translate;
        self.dialog = Dialog::Speech;
    }
    pub(super) fn help(&mut self, context: &Context) {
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
}
