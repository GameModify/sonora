use super::*;

#[derive(Default)]
pub(super) struct Selection {
    pub catalog: Option<Playlist>,
    pub mixed: Option<String>,
    checked: Vec<bool>,
    draft: Option<Vec<bool>>,
    pub limit: u32,
    shown: bool,
    covers: covers::Covers,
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
    pub fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    fn picker(&mut self, ctx: &Context, network: &Network, icon: Arc<IconData>) {
        if !self.is_open() {
            self.shown = false;
            return;
        }
        let size = vec2(790., 566.);
        let mut action = Decision::Wait;
        if ctx.embed_viewports() {
            let mut open = true;
            Window::new("Выбор видео")
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .default_size(size)
                .show(ctx, |ui| {
                    ui.set_min_size(size - vec2(28., 24.));
                    action = self.content(ui, network, false);
                });
            if !open {
                action = Decision::Cancel;
            }
        } else {
            let mut builder = ViewportBuilder::default()
                .with_icon(icon)
                .with_title("Выбор видео")
                .with_inner_size(size)
                .with_resizable(false)
                .with_decorations(false)
                .with_taskbar(false)
                .with_visible(self.shown);
            if !self.shown {
                if let Some(parent) = ctx.input(|input| input.viewport().inner_rect) {
                    builder = builder.with_position(parent.center() - size * 0.5);
                }
                self.shown = true;
                ctx.request_repaint_of(ViewportId::ROOT);
            }
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("playlist-picker"),
                builder,
                |child, _| {
                    CentralPanel::default()
                        .frame(
                            Frame::new()
                                .fill(WHITE)
                                .inner_margin(Margin::symmetric(14, 8)),
                        )
                        .show(child, |ui| action = self.content(ui, network, true));
                    if child.input(|input| {
                        input.viewport().close_requested() || input.key_pressed(Key::Escape)
                    }) {
                        action = Decision::Cancel;
                    }
                },
            );
        }
        if !matches!(action, Decision::Wait) {
            self.finish(action);
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    fn finish(&mut self, action: Decision) {
        self.shown = false;
        if matches!(action, Decision::Accept) {
            if let Some(checked) = self.draft.take() {
                self.checked = checked;
            }
        } else {
            self.draft = None;
            if !self.checked.iter().any(|checked| *checked) {
                *self = Self::default();
            }
        }
    }

    fn content(&mut self, ui: &mut Ui, network: &Network, native: bool) -> Decision {
        let (Some(list), Some(draft)) = (&self.catalog, &mut self.draft) else {
            return Decision::Cancel;
        };
        ui.spacing_mut().item_spacing = vec2(8., 4.);
        let width = ui.available_width();
        let (head, drag) = ui.allocate_exact_size(vec2(width - 40., 32.), Sense::drag());
        if native {
            if drag.is_pointer_button_down_on() && ui.input(|input| input.pointer.primary_pressed())
            {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
            drag.on_hover_cursor(CursorIcon::Grab)
                .on_hover_text(&list.title);
        }
        let title = ui.painter().layout(
            list.title.clone(),
            FontId::new(18., FontFamily::Name("semi".into())),
            INK,
            f32::INFINITY,
        );
        ui.painter().with_clip_rect(head).galley(
            head.left_center() - vec2(0., title.size().y / 2.),
            title,
            INK,
        );
        if dialogs::close_button(ui, head.right_center() + vec2(24., 0.)) {
            return Decision::Cancel;
        }
        ui.horizontal(|ui| {
            if button(ui, "Выбрать все", 144., true).clicked() {
                draft.fill(true);
                self.covers.reset();
            }
            if button(ui, "Снять все", 124., false).clicked() {
                draft.fill(false);
                self.covers.reset();
            }
            let count = draft.iter().filter(|checked| **checked).count();
            ui.add_space(6.);
            ui.label(RichText::new(format!("Выбрано {count} из {}", draft.len())).color(MUTED));
        });
        let rows = ((ui.available_height() - 44.) / 39.).floor().max(5.);
        let height = rows * 39. - 2.;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(width - 248., height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(width - 248.);
                    ui.spacing_mut().item_spacing.y = 2.;
                    ScrollArea::vertical()
                        .id_salt("episodes")
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show_rows(ui, 37., draft.len(), |ui, range| {
                            for index in range {
                                let entry = &list.entries[index];
                                if episode_row(ui, entry, draft[index]) {
                                    draft[index] = !draft[index];
                                    if draft[index] {
                                        self.covers.touch(index);
                                    }
                                }
                            }
                        });
                },
            );
            ui.vertical(|ui| {
                ui.set_width(240.);
                self.covers.draw(ui, list, draft, network);
            });
        });
        let mut decision = Decision::Wait;
        ui.add_space((ui.available_height() - 37.).max(0.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let enabled = draft.iter().any(|checked| *checked);
            if ui
                .add_enabled_ui(enabled, |ui| button(ui, "Применить", 146., true))
                .inner
                .clicked()
            {
                decision = Decision::Accept;
            }
            if button(ui, "Отмена", 113., false).clicked() {
                decision = Decision::Cancel;
            }
        });
        decision
    }
}

enum Decision {
    Wait,
    Accept,
    Cancel,
}

fn episode_row(ui: &mut Ui, entry: &Episode, checked: bool) -> bool {
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 37.), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), checked, &entry.title)
    });
    let painter = ui.painter();
    let highlight = accent(ui);
    if response.hovered() || response.has_focus() {
        painter.rect_filled(row, 7, tint(ui).lerp_to_gamma(highlight, 0.10));
    } else if checked {
        painter.rect_filled(row, 7, tint(ui).lerp_to_gamma(WHITE, 0.50));
    }
    let center = row.left_center() + vec2(19., 0.);
    let square = Rect::from_center_size(center, Vec2::splat(23.));
    painter.rect(
        square,
        4,
        if checked { highlight } else { WHITE },
        Stroke::new(
            1.6_f32,
            if checked || response.hovered() {
                highlight
            } else {
                MUTED
            },
        ),
        StrokeKind::Inside,
    );
    if checked {
        painter.add(Shape::line(
            vec![
                center + vec2(-6., 0.),
                center + vec2(-1.6, 4.4),
                center + vec2(6.5, -4.5),
            ],
            Stroke::new(2.4_f32, WHITE),
        ));
    }
    painter.text(
        row.left_center() + vec2(55., 0.),
        Align2::CENTER_CENTER,
        format!("{:03}", entry.number),
        FontId::proportional(13.),
        MUTED,
    );
    let mut job = text::LayoutJob::simple_singleline(
        entry.title.clone(),
        FontId::proportional(size(ui).clamp(12., 19.)),
        INK,
    );
    job.wrap = epaint::text::TextWrapping::truncate_at_width((row.width() - 88.).max(1.));
    let title = painter.layout_job(job);
    let truncated = title.elided;
    painter.galley(
        row.left_center() + vec2(78., -title.size().y * 0.5),
        title,
        INK,
    );
    if truncated {
        response.clone().on_hover_text(&entry.title);
    }
    response.clicked()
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
            self.selection
                .picker(ctx, &self.network, self.window_icon.clone());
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires SONORA_TEST_EXE and SONORA_TEST_LIST"]
    fn youtube_live_checks_entire_row_and_applies_only_the_draft() -> anyhow::Result<()> {
        let ctx = Context::default();
        Appearance::default().apply(&ctx, true);
        let catalog = list(&std::env::var("SONORA_TEST_LIST")?, "", &State::default())?;
        assert!(catalog.entries.len() >= 3);
        assert!(!catalog.cover.is_empty());
        assert!(!catalog.entries[0].cover.is_empty());
        let mut picker = Selection::default();
        picker.open(catalog, 720);
        let mut render = |events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(790., 566.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let result = CentralPanel::default()
                    .frame(Frame::new().inner_margin(Margin::symmetric(14, 8)))
                    .show(ctx, |ui| picker.content(ui, &Network::default(), true))
                    .inner;
                if !matches!(result, Decision::Wait) {
                    picker.finish(result);
                }
            });
        };
        render(vec![]);
        render(vec![]);
        for pos in [
            pos2(205., 62.),
            pos2(33., 102.),
            pos2(370., 182.),
            pos2(715., 539.),
        ] {
            for pressed in [true, false] {
                render(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
        }
        assert!(!picker.is_open());
        assert_eq!(
            picker
                .selected()
                .map(|episode| episode.number)
                .collect::<Vec<_>>(),
            [1, 3]
        );
        picker.draft = Some(vec![true; picker.checked.len()]);
        picker.finish(Decision::Cancel);
        assert_eq!(picker.selected().count(), 2);
        Ok(())
    }
}
