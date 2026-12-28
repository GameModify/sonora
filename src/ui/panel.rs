use super::*;
impl App {
    pub(super) fn panel(&mut self, ui: &mut Ui) -> (Vec<usize>, Vec<String>, String) {
        let width = ui.available_width();
        ui.horizontal(|ui| {
            let response = edit(
                ui,
                &mut self.url,
                width - 244.,
                "Ссылка на YouTube или запись Twitch",
            );
            if response.changed() {
                self.reset()
            }
            if button(ui, "Получить", 108., false).clicked()
                || response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
            {
                self.load();
            }
            if button(ui, "Из файла…", 110., false).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        "Аудио и видео",
                        &[
                            "mp4", "mkv", "webm", "mov", "avi", "ts", "m4a", "mp3", "opus", "ogg",
                            "flac", "wav", "aac", "m4v",
                        ],
                    )
                    .pick_file()
                {
                    self.reset();
                    self.url.clear();
                    self.local = Some(path);
                    self.mode = Mode::Audio;
                }
            }
        });
        let title = self.source_summary(ui, width);
        let parts = self.track_controls(ui, width);
        let (formats, name) = self.destination(ui, width, &title);
        (parts, formats, name)
    }
    fn source_summary(&mut self, ui: &mut Ui, width: f32) -> String {
        let (title, desc) = if let Some(metadata) = &self.info {
            (metadata.title.clone(), metadata.by.clone())
        } else if let Some(path) = &self.local {
            (
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                "Файл на компьютере".into(),
            )
        } else {
            (
                "Видео, звук или текст".into(),
                "Вставьте ссылку и нажмите Enter или откройте файл.".into(),
            )
        };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(140., 78.), Sense::hover());
            if let Some(picture) = &self.poster {
                Image::new(picture).corner_radius(9).paint_at(ui, rect);
            } else {
                ui.painter().rect_filled(rect, 10., PALE);
                for (index, height) in [
                    3., 9., 6., 14., 8., 19., 5., 12., 23., 10., 16., 6., 11., 7., 3.,
                ]
                .iter()
                .enumerate()
                {
                    let coordinate = rect.left() + 14. + index as f32 * 8.;
                    let center = rect.center().y;
                    ui.painter().line_segment(
                        [
                            pos2(coordinate, center - height),
                            pos2(coordinate, center + height),
                        ],
                        Stroke::new(3.0_f32, Color32::from_rgb(105, 182, 168)),
                    );
                }
            }
            ui.vertical(|ui| {
                ui.add_space(9.);
                ui.add(Label::new(RichText::new(&title).size(18.).strong()).truncate())
                    .on_hover_text(&title);
                ui.add(Label::new(RichText::new(desc).color(MUTED)).truncate());
            });
        });
        ui.horizontal(|ui| {
            for (mode, caption) in [
                (Mode::Video, "Видео со звуком"),
                (Mode::Audio, "Только звук"),
                (Mode::Transcript, "Только текст"),
            ] {
                let active = mode == self.mode;
                let control = Button::new(
                    RichText::new(caption)
                        .color(if active { GREEN } else { MUTED })
                        .strong(),
                )
                .fill(if active { PALE } else { BG })
                .stroke(Stroke::NONE)
                .corner_radius(8);
                if ui
                    .add_enabled_ui(!(mode == Mode::Video && self.local.is_some()), |ui| {
                        ui.add_sized([(width - 22.) / 3., 36.], control)
                    })
                    .inner
                    .clicked()
                {
                    self.mode = mode;
                    self.quality = 0;
                }
            }
        });
        title
    }
    fn track_controls(&mut self, ui: &mut Ui, width: f32) -> Vec<usize> {
        let format_width = (width - 10.) * 0.32;
        ui.horizontal(|ui| {
            ui.add_sized([format_width, 20.], Label::new("Формат").halign(Align::Min));
            ui.label(if self.local.is_some() {
                "Исходный файл"
            } else {
                "Качество"
            });
        });
        let mut parts = vec![];
        ui.horizontal(|ui| {
            match self.mode {
                Mode::Video => {
                    combo(ui, "video", format_width, &mut self.video, &VIDEO);
                }
                Mode::Audio => {
                    combo(ui, "audio", format_width, &mut self.audio, &AUDIO);
                }
                Mode::Transcript => {
                    combo(ui, "text", format_width, &mut 0, &["TXT"]);
                }
            }
            if let Some(path) = &self.local {
                ui.add(
                    Label::new(path.file_name().unwrap_or_default().to_string_lossy()).truncate(),
                );
            } else {
                let options = self
                    .info
                    .as_ref()
                    .map(|media| {
                        media.options(
                            self.mode == Mode::Video,
                            if self.mode == Mode::Video {
                                VIDEO[self.video]
                            } else {
                                AUDIO[self.audio]
                            },
                        )
                    })
                    .unwrap_or_default();
                let labels: Vec<_> = options.iter().map(|choice| choice.0.as_str()).collect();
                self.quality = self.quality.min(options.len().saturating_sub(1));
                combo(
                    ui,
                    "quality",
                    width - format_width - 12.,
                    &mut self.quality,
                    &labels,
                );
                if let Some(option) = options.get(self.quality) {
                    parts = option.1.clone();
                }
            }
        });
        ui.horizontal(|ui| {
            if self.mode == Mode::Video {
                ui.checkbox(&mut self.extra, "Отдельный звук");
                if combo(ui, "extra", 108., &mut self.audio, &AUDIO) {
                    self.extra = true;
                }
            }
            if self.mode != Mode::Transcript {
                ui.checkbox(&mut self.txt, "Текст в TXT");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.scope(|ui| {
                    if combo(ui, "lang", 156., &mut self.lang, &LANG) {
                        self.txt = true;
                        if self.lang != 2 {
                            self.translate = false;
                        }
                    }
                });
                ui.label("Язык речи");
            });
        });
        parts
    }
    fn destination(&mut self, ui: &mut Ui, width: f32, title: &str) -> (Vec<String>, String) {
        let mut formats = vec![];
        if self.mode == Mode::Video {
            formats.push(VIDEO[self.video].to_string());
        }
        if self.mode == Mode::Audio || self.mode == Mode::Video && self.extra {
            formats.push(AUDIO[self.audio].to_string());
        }
        if self.txt || self.mode == Mode::Transcript {
            formats.push("TXT".into());
        }
        let placeholder = if self.info.is_none() && self.local.is_none() {
            "Автоматически по названию"
        } else {
            title
        };
        let name = clean(if self.name.trim().is_empty() {
            placeholder
        } else {
            &self.name
        });
        ui.horizontal(|ui| {
            ui.add_sized([112., 24.], Label::new("Имя файла").halign(Align::Min));
            edit(ui, &mut self.name, width - 135., &clean(placeholder));
        });
        ui.horizontal(|ui| {
            ui.add_sized([112., 24.], Label::new("Сохранить в").halign(Align::Min));
            ui.add_sized(
                [width - 251., 32.],
                Label::new(self.folder.to_string_lossy())
                    .truncate()
                    .halign(Align::Min),
            )
            .on_hover_text(self.folder.to_string_lossy());
            if button(ui, "Выбрать…", 110., false).clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    store("folder", &path.to_string_lossy());
                    self.folder = path;
                }
            }
        });
        ui.horizontal(|ui| {
            let mut list = formats.join(" + ");
            if self.translate && formats.contains(&"TXT".into()) {
                list.push_str(" + RU.TXT");
            }
            ui.label(
                RichText::new(format!("{}    ·    {}", short(&name, 40), list))
                    .color(MUTED)
                    .size(14.),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.link("Как работает TXT?").clicked() {
                    self.dialog = 1;
                }
            });
        });
        (formats, name)
    }
}
