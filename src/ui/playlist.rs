use super::*;

#[derive(Default)]
pub(super) struct Selection {
    pub catalog: Option<Playlist>,
    pub mixed: Option<String>,
    checked: Vec<bool>,
    draft: Option<Vec<bool>>,
    pub limit: u32,
}
impl Selection {
    pub fn open(&mut self, catalog: Playlist, limit: u32) {
        self.checked = vec![false; catalog.entries.len()];
        self.draft = Some(vec![true; catalog.entries.len()]);
        self.catalog = Some(catalog);
        self.limit = limit;
    }
    pub fn selected(&self) -> impl Iterator<Item = &Episode> {
        self.catalog
            .iter()
            .flat_map(|list| &list.entries)
            .zip(&self.checked)
            .filter_map(|(episode, checked)| checked.then_some(episode))
    }
    pub fn summary(&mut self, ui: &mut Ui) {
        let Some(list) = self.catalog.as_ref() else {
            return;
        };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(140., 78.), Sense::hover());
            ui.painter().rect_filled(rect, 10., tint(ui));
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                format!(
                    "{} / {}",
                    self.checked.iter().filter(|checked| **checked).count(),
                    list.entries.len()
                ),
                FontId::proportional(21.),
                accent(ui),
            );
            ui.vertical(|ui| {
                ui.add(
                    Label::new(RichText::new(&list.title).size(size(ui) + 2.).strong()).truncate(),
                )
                .on_hover_text(&list.title);
                ui.horizontal(|ui| {
                    if button(ui, "Выбрать видео", 168., false).clicked() {
                        self.draft = Some(self.checked.clone());
                    }
                    ui.label("Плейлист YouTube");
                });
            });
        });
    }
    fn picker(&mut self, ctx: &Context) {
        let (Some(list), Some(draft)) = (&self.catalog, &mut self.draft) else {
            return;
        };
        let mut accept = false;
        let mut cancel = false;
        let response = Modal::new(Id::new("pick-videos")).show(ctx, |ui| {
            ui.set_width(590.);
            ui.add(Label::new(RichText::new(&list.title).size(19.).strong()).truncate())
                .on_hover_text(&list.title);
            let count = draft.iter().filter(|checked| **checked).count();
            ui.horizontal(|ui| {
                ui.label(format!("Выбрано {count} из {}", draft.len()));
                if ui.link("Выбрать все").clicked() {
                    draft.fill(true);
                }
                if ui.link("Снять все").clicked() {
                    draft.fill(false);
                }
            });
            ui.separator();
            ScrollArea::vertical()
                .max_height(310.)
                .auto_shrink([false, false])
                .show_rows(ui, 30., draft.len(), |ui, range| {
                    for index in range {
                        let episode = &list.entries[index];
                        ui.push_id(index, |ui| {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut draft[index], format!("{:03}", episode.number));
                                let title = ui
                                    .add(
                                        Label::new(&episode.title).truncate().sense(Sense::click()),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(&episode.title);
                                if title.clicked() {
                                    draft[index] = !draft[index];
                                }
                            })
                        });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                cancel = button(ui, "Отмена", 115., false).clicked();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    accept = ui
                        .add_enabled_ui(count > 0, |ui| button(ui, "Применить", 155., true))
                        .inner
                        .clicked();
                });
            });
        });
        if accept && draft.iter().any(|checked| *checked) {
            self.checked = draft.clone();
            self.draft = None;
        } else if cancel || response.should_close() {
            self.draft = None;
            if !self.checked.iter().any(|checked| *checked) {
                *self = Self::default();
            }
        }
    }
}

impl App {
    pub(super) fn playlist_dialog(&mut self, ctx: &Context) {
        if let Some(link) = self.selection.mixed.clone() {
            let mut action = None;
            let response = Modal::new(Id::new("mixed-link")).show(ctx, |ui| {
                ui.set_width(490.);
                ui.heading("Видео входит в плейлист");
                ui.label("Что открыть для скачивания?");
                ui.horizontal(|ui| {
                    if button(ui, "Только это видео", 222., false).clicked() {
                        action = Some(false);
                    }
                    if button(ui, "Открыть плейлист", 240., true).clicked() {
                        action = Some(true);
                    }
                });
                if ui.link("Отмена").clicked() {
                    self.selection.mixed = None;
                }
            });
            if response.should_close() {
                self.selection.mixed = None;
            }
            if let Some(all) = action {
                self.selection.mixed = None;
                self.lookup(
                    if all {
                        link
                    } else {
                        self.url.trim().to_owned()
                    },
                    all,
                );
            }
        } else {
            self.selection.picker(ctx);
        }
    }
    pub(super) fn resolution_menu(&mut self, ui: &mut Ui, width: f32) {
        if self.mode != Mode::Video {
            ui.label("Лучшая доступная аудиодорожка");
            return;
        }
        let mut limits = vec![0, 2160, 1440, 1080, 720, 480, 360, 240, 144];
        let limit = self.selection.limit;
        if !limits.contains(&limit) {
            limits.push(limit);
        }
        let mut index = limits
            .iter()
            .position(|height| *height == limit)
            .unwrap_or_default();
        let labels: Vec<_> = limits
            .iter()
            .map(|height| {
                if *height == 0 {
                    "Лучшее доступное".into()
                } else {
                    format!("До {height}p")
                }
            })
            .collect();
        if combo(ui, "batch-resolution", width, &mut index, &labels) {
            self.selection.limit = limits[index];
            self.remember_height(limits[index]);
        }
    }
}
