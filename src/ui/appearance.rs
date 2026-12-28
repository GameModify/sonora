use super::*;

pub(super) const FONTS: [&str; 3] = ["Tahoma", "Segoe UI", "Arial"];
pub(super) const THEMES: [&str; 3] = ["Мята", "Синий", "Контраст"];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Appearance {
    pub font: usize,
    pub size: u8,
    pub theme: usize,
    pub animations: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            font: 1,
            size: 14,
            theme: 0,
            animations: true,
        }
    }
}

impl Appearance {
    pub fn load() -> Self {
        let typeface = read("typeface");
        let theme = read("colorStyle");
        Self {
            font: FONTS
                .iter()
                .position(|name| *name == typeface)
                .unwrap_or(Self::default().font),
            size: read("textSize")
                .parse()
                .ok()
                .filter(|size| (6..=20).contains(size))
                .unwrap_or(Self::default().size),
            theme: THEMES
                .iter()
                .position(|name| *name == theme)
                .unwrap_or_default(),
            animations: read("motion") != "0",
        }
    }

    pub fn save(self) {
        store("typeface", FONTS[self.font]);
        store("textSize", &self.size.to_string());
        store("colorStyle", THEMES[self.theme]);
        store("motion", if self.animations { "1" } else { "0" });
    }

    pub fn apply(self, context: &Context, change_font: bool) {
        if change_font {
            self.install_font(context);
        }
        let (accent, tint, background) = self.palette();
        context.style_mut(|style| {
            for key in [TextStyle::Button, TextStyle::Body] {
                style
                    .text_styles
                    .insert(key, FontId::proportional(self.size as f32));
            }
            style.animation_time = if self.animations { 0.14 } else { 0. };
            let visuals = &mut style.visuals;
            visuals.panel_fill = background;
            visuals.hyperlink_color = accent;
            visuals.widgets.active.bg_fill = tint;
            visuals.widgets.active.weak_bg_fill = tint;
            visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, accent);
            visuals.widgets.active.fg_stroke.color = accent;
            visuals.widgets.hovered.fg_stroke.color = accent;
            visuals.widgets.open.bg_fill = tint;
            visuals.widgets.open.weak_bg_fill = tint;
            visuals.widgets.open.bg_stroke = Stroke::new(1.2_f32, accent);
            visuals.widgets.inactive.fg_stroke.color = accent;
            visuals.widgets.inactive.bg_fill = WHITE;
            visuals.widgets.hovered.bg_fill = tint;
            visuals.widgets.noninteractive.bg_stroke.color = accent.lerp_to_gamma(WHITE, 0.78);
            visuals.selection.bg_fill = tint;
            visuals.selection.stroke = Stroke::new(1.4_f32, accent);
            visuals.widgets.hovered.weak_bg_fill = tint;
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, accent);
            visuals.widgets.inactive.bg_stroke = Stroke::new(
                1.0_f32,
                if self.theme == 2 {
                    Color32::from_gray(110)
                } else {
                    accent.lerp_to_gamma(WHITE, 0.73)
                },
            );
        });
        context.request_repaint_of(ViewportId::ROOT);
    }

    pub(super) fn palette(self) -> (Color32, Color32, Color32) {
        match self.theme {
            1 => (
                Color32::from_rgb(27, 78, 172),
                Color32::from_rgb(223, 235, 255),
                Color32::from_rgb(240, 244, 251),
            ),
            2 => (
                Color32::from_rgb(15, 20, 29),
                Color32::from_rgb(218, 225, 236),
                Color32::from_rgb(235, 238, 243),
            ),
            _ => (GREEN, PALE, BG),
        }
    }

    pub(super) fn icon(self) -> IconData {
        let mut pixels = image::load_from_memory(include_bytes!("../../Sonora.ico"))
            .expect("bundled icon")
            .into_rgba8();
        let accent = self.palette().0;
        // Preserve the antialiased white waveform and alpha of the original artwork.
        for pixel in pixels.pixels_mut() {
            let white = (pixel[0] as f32 - 6.).max(0.) / 249.;
            let color = accent.lerp_to_gamma(WHITE, white);
            pixel.0[..3].copy_from_slice(&color.to_array()[..3]);
        }
        IconData {
            width: pixels.width(),
            height: pixels.height(),
            rgba: pixels.into_raw(),
        }
    }
    fn install_font(self, context: &Context) {
        let (regular, bold) = [
            ("tahoma.ttf", "tahomabd.ttf"),
            ("segoeui.ttf", "seguisb.ttf"),
            ("arial.ttf", "arialbd.ttf"),
        ][self.font];
        let mut fonts = FontDefinitions::default();
        for (name, file) in [("Body", regular), ("Semi", bold)] {
            if let Ok(data) = std::fs::read(
                PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))
                    .join("Fonts")
                    .join(file),
            ) {
                fonts
                    .font_data
                    .insert(name.into(), Arc::new(FontData::from_owned(data)));
                if name == "Body" {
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
        let fallback = fonts.families[&FontFamily::Proportional].clone();
        fonts
            .families
            .entry(FontFamily::Name("semi".into()))
            .or_insert(fallback);
        context.set_fonts(fonts);
    }
}
pub(super) fn accent(ui: &Ui) -> Color32 {
    ui.visuals().selection.stroke.color
}
pub(super) fn tint(ui: &Ui) -> Color32 {
    ui.visuals().selection.bg_fill
}
pub(super) fn size(ui: &Ui) -> f32 {
    TextStyle::Body.resolve(ui.style()).size
}
pub(super) fn motion(ui: &Ui, id: Id, enabled: bool) -> f32 {
    if ui.style().animation_time == 0. {
        return if enabled { 1. } else { 0. };
    }
    ui.ctx()
        .animate_bool_with_time(id, enabled, ui.style().animation_time)
}
