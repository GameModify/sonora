//! Only request visible YouTube artwork. Keep a small cache for the open list.
use super::*;
use std::collections::VecDeque;

type ImageRequest = thread::JoinHandle<Option<ColorImage>>;
#[derive(Default)]
pub(super) struct Covers {
    cache: VecDeque<(String, Option<TextureHandle>)>,
    pending: Option<(String, ImageRequest)>,
    recent: Vec<usize>,
}
impl Covers {
    pub fn touch(&mut self, index: usize) {
        self.recent.retain(|entry| *entry != index);
        self.recent.insert(0, index);
        self.recent.truncate(6);
    }
    pub fn reset(&mut self) {
        self.recent.clear();
    }
    fn image(&mut self, ui: &Ui, rect: Rect, url: &str, network: &Network) {
        ui.painter().rect_filled(rect, 7., tint(ui));
        if url.is_empty() {
            return;
        }
        if let Some(position) = self.cache.iter().position(|(key, _)| key == url) {
            let item = self.cache.remove(position).unwrap();
            if let Some(texture) = &item.1 {
                let ratio = texture.aspect_ratio() / (rect.width() / rect.height());
                let uv = Rect::from_center_size(
                    pos2(0.5, 0.5),
                    vec2((1. / ratio).min(1.), ratio.min(1.)),
                );
                Image::new(texture)
                    .uv(uv)
                    .corner_radius(7)
                    .paint_at(ui, rect);
            } else {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Нет фото",
                    FontId::proportional(12.),
                    MUTED,
                );
            }
            self.cache.push_front(item);
            return;
        }
        if self.pending.is_none() {
            if let Ok(proxy) = network.value() {
                let source = url.to_owned();
                self.pending = Some((
                    source.clone(),
                    thread::spawn(move || {
                        let bytes = cover(&source, &proxy).ok()?;
                        let pixels = image::load_from_memory(&bytes)
                            .ok()?
                            .thumbnail(480, 270)
                            .to_rgba8();
                        Some(ColorImage::from_rgba_unmultiplied(
                            [pixels.width() as usize, pixels.height() as usize],
                            pixels.as_raw(),
                        ))
                    }),
                ));
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(80));
    }

    pub fn draw(&mut self, ui: &mut Ui, list: &Playlist, checks: &[bool], network: &Network) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            let (url, job) = self.pending.take().unwrap();
            let texture = job.join().ok().flatten().map(|pixels| {
                ui.ctx()
                    .load_texture("playlist-cover", pixels, TextureOptions::LINEAR)
            });
            self.cache.push_front((url, texture));
            self.cache.truncate(18);
        }
        let count = checks.iter().filter(|item| **item).count();
        let all = count == checks.len();
        let mut visible: Vec<_> = self
            .recent
            .iter()
            .copied()
            .filter(|index| checks[*index])
            .collect();
        for (index, checked) in checks.iter().enumerate() {
            if visible.len() == 6 {
                break;
            }
            if *checked && !visible.contains(&index) {
                visible.push(index);
            }
        }
        let focus = if all {
            None
        } else {
            visible.first().map(|index| &list.entries[*index])
        };
        let (url, title) = match focus {
            Some(entry) => (&entry.cover, &entry.title),
            None => (&list.cover, &list.title),
        };
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, width * 9. / 16.), Sense::hover());
        self.image(ui, rect, url, network);
        ui.add(Label::new(RichText::new(title).strong().size(size(ui).clamp(12., 16.))).truncate())
            .on_hover_text(title);
        if count <= 1 || all {
            return;
        }
        let side = (width - 12.) / 3.;
        let (grid, _) = ui.allocate_exact_size(vec2(width, 2. * side + 6.), Sense::hover());
        for (slot, index) in visible.iter().enumerate() {
            let rect = Rect::from_min_size(
                grid.min + vec2((slot % 3) as f32, (slot / 3) as f32) * (side + 6.),
                Vec2::splat(side),
            );
            let entry = &list.entries[*index];
            self.image(ui, rect, &entry.cover, network);
            if ui
                .interact(rect, ui.id().with(("preview", index)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(&entry.title)
                .clicked()
            {
                self.touch(*index);
            }
            let badge = Rect::from_min_size(rect.left_bottom() + vec2(3., -21.), vec2(36., 18.));
            ui.painter()
                .rect_filled(badge, 4., Color32::from_black_alpha(185));
            ui.painter().text(
                badge.center(),
                Align2::CENTER_CENTER,
                entry.number,
                FontId::proportional(12.),
                WHITE,
            );
        }
        if count > visible.len() {
            ui.label(RichText::new(format!("Ещё {}", count - visible.len())).color(MUTED));
        }
    }
}
