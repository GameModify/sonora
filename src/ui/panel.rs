use super::*;
impl App {
    pub(super) fn restore_quality(&mut self) {
        self.quality = 0;
        if self.mode != Mode::Video || !self.remember || self.preferred == 0 {
            return;
        }
        if let Some(info) = &self.info {
            let choices = info.options(true, VIDEO[self.video]);
            if let Some(index) = info.choose(&choices, self.preferred) {
                self.quality = index;
            } else if !choices.is_empty() {
                self.quality = choices.len() - 1;
                self.status = format!("Нет качества до {}p. Проверьте выбор.", self.preferred);
            }
        }
    }
    pub(super) fn remember_height(&mut self, height: u32) {
        if self.remember {
            self.preferred = height;
            store("videoHeight", &height.to_string());
        }
    }
    fn remember_control(&mut self, ui: &mut Ui) {
        let changed = ui
            .checkbox(&mut self.remember, "Запоминать качество")
            .on_hover_text("Выбирать такое же разрешение или ближайшее ниже после перезапуска и для новых ссылок.")
            .changed();
        if !changed {
            return;
        }
        if self.remember {
            if self.selection.catalog.is_some() {
                self.remember_height(self.selection.limit);
            } else if let Some(info) = &self.info {
                if let Some((_, parts)) = info.options(true, VIDEO[self.video]).get(self.quality) {
                    self.remember_height(info.height(parts));
                }
            }
        } else {
            self.preferred = 0;
            store("videoHeight", "0");
        }
        store("rememberQuality", if self.remember { "1" } else { "0" });
    }
    pub(super) fn panel(
        &mut self,
        ui: &mut Ui,
        frame: &eframe::Frame,
    ) -> (Vec<usize>, Vec<String>, String) {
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
                    .set_parent(frame)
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
        let (formats, name) = self.destination(ui, width, &title, frame);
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
        if self.selection.catalog.is_some() {
            self.selection.summary(ui);
        } else {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(140., 78.), Sense::hover());
                if let Some(picture) = &self.poster {
                    Image::new(picture).corner_radius(9).paint_at(ui, rect);
                } else {
                    ui.painter().rect_filled(rect, 10., tint(ui));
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
                            Stroke::new(3.0_f32, accent(ui).lerp_to_gamma(WHITE, 0.36)),
                        );
                    }
                }
                ui.vertical(|ui| {
                    ui.add_space(9.);
                    ui.add(
                        Label::new(RichText::new(&title).size(size(ui) + 2.).strong()).truncate(),
                    )
                    .on_hover_text(&title);
                    ui.add(Label::new(RichText::new(desc).color(MUTED)).truncate());
                });
            });
        }
        ui.horizontal(|ui| {
            for (mode, caption) in [
                (Mode::Video, "Видео со звуком"),
                (Mode::Audio, "Только звук"),
                (Mode::Transcript, "Только текст"),
            ] {
                let active = mode == self.mode;
                if ui
                    .add_enabled_ui(!(mode == Mode::Video && self.local.is_some()), |ui| {
                        widgets::mode_button(ui, caption, (width - 22.) / 3., active)
                    })
                    .inner
                    .clicked()
                {
                    self.mode = mode;
                    if !active {
                        self.restore_quality();
                    }
                }
            }
        });
        title
    }
    fn track_controls(&mut self, ui: &mut Ui, width: f32) -> Vec<usize> {
        let format_width = (width - 10.) * 0.32;
        ui.horizontal(|ui| {
            widgets::field_label(ui, "Формат", format_width);
            ui.label(if self.local.is_some() {
                "Исходный файл"
            } else {
                "Качество"
            });
            if self.mode == Mode::Video && self.local.is_none() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.remember_control(ui)
                });
            }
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
            if self.selection.catalog.is_some() {
                self.resolution_menu(ui, width - format_width - 12.);
            } else if let Some(path) = &self.local {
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
                let changed = combo(
                    ui,
                    "quality",
                    width - format_width - 12.,
                    &mut self.quality,
                    &labels,
                );
                if let Some(option) = options.get(self.quality) {
                    parts = option.1.clone();
                    if self.mode == Mode::Video && changed {
                        if let Some(info) = &self.info {
                            self.remember_height(info.height(&parts));
                        }
                    }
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
    fn destination(
        &mut self,
        ui: &mut Ui,
        width: f32,
        title: &str,
        frame: &eframe::Frame,
    ) -> (Vec<String>, String) {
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
        let placeholder = if self.selection.catalog.is_some() {
            "По названию каждого видео"
        } else if self.info.is_none() && self.local.is_none() {
            "Автоматически по названию"
        } else {
            title
        };
        let name_width = 99. + (size(ui) - 16.).max(0.) * 9.;
        ui.horizontal(|ui| {
            widgets::field_label(ui, "Имя файла", name_width);
            edit(
                ui,
                &mut self.name,
                width - name_width - 10.,
                &clean(placeholder),
            );
        });
        ui.horizontal(|ui| {
            widgets::field_label(ui, "Сохранить в", name_width);
            let location = self.folder.to_string_lossy();
            widgets::folder_path(ui, &location, width - name_width - 130.);
            if button(ui, "Выбрать…", 110., false).clicked() {
                let mut picker = rfd::FileDialog::new().set_parent(frame);
                if self.folder.is_dir() {
                    picker = picker.set_directory(&self.folder);
                }
                if let Some(path) = picker.pick_folder() {
                    store("folder", &path.to_string_lossy());
                    self.folder = path;
                }
            }
        });
        let name = if self.name.trim().is_empty() {
            placeholder.to_owned()
        } else {
            self.name.clone()
        };
        let name = if let Some(first) = self.selection.selected().next() {
            first.filename(&self.name)
        } else {
            name
        };
        let safe_name = clean(&name);
        let suffixes = extensions(&formats, self.translate && self.lang == 2);
        if self.preview.as_ref().is_none_or(|last| {
            last.folder != self.folder || last.input != safe_name || last.extensions != suffixes
        }) {
            let stem = available_stem(&self.folder, &safe_name, &suffixes);
            self.preview = Some(Preview {
                folder: self.folder.clone(),
                input: safe_name,
                stem,
                extensions: suffixes,
            });
        }
        if let Some(preview) = &self.preview {
            if preview.draw(ui, width) {
                self.dialog = if self.dialog == Dialog::Help {
                    Dialog::Closed
                } else {
                    Dialog::Help
                };
            }
        }
        (formats, name)
    }
}

pub(super) struct Preview {
    folder: PathBuf,
    input: String,
    stem: String,
    extensions: Vec<String>,
}

impl Preview {
    fn draw(&self, ui: &mut Ui, width: f32) -> bool {
        let names: Vec<_> = self
            .extensions
            .iter()
            .map(|extension| format!("{}.{extension}", self.stem))
            .collect();
        let full = names.join("\n");
        let preview_width = width - 165. - (size(ui) - 16.).max(0.) * 10.;
        let font = FontId::proportional(size(ui) - 1.);
        let measure = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), INK)
                .size()
                .x
        };

        let format_names = |stem: &str| {
            self.extensions
                .iter()
                .map(|suffix| format!("{stem}.{suffix}"))
                .collect::<Vec<_>>()
                .join(",  ")
        };
        let mut line = format_names(&self.stem);
        if measure(&line) > preview_width {
            let mut low = 2;
            let mut high = self.stem.chars().count();
            while low < high {
                let middle = (low + high).div_ceil(2);
                if measure(&format_names(&short(&self.stem, middle))) <= preview_width {
                    low = middle;
                } else {
                    high = middle - 1;
                }
            }
            line = format_names(&short(&self.stem, low));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(line).color(INK).size(size(ui) - 1.))
                .on_hover_text(full);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.link("Как работает TXT?").clicked()
            })
            .inner
        })
        .inner
    }
}
