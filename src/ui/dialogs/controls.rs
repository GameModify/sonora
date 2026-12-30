use super::*;
pub(super) fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}
pub(super) fn label(ui: &Ui, position: Pos2, text: &str, color: Color32) {
    ui.painter().text(
        position,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(size(ui).min(17.)),
        color,
    );
}

pub(super) fn surface(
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
pub(in crate::ui) fn close_button(ui: &mut Ui, center: Pos2) -> bool {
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
pub(super) fn action_label(ui: &Ui, caption: &str, font: FontId, color: Color32) -> Arc<Galley> {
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
pub(super) fn action(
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
pub(super) fn switch(ui: &mut Ui, origin: Pos2, caption: &str, value: &mut bool) {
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
