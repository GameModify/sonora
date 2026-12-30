use super::*;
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
pub(super) fn appearance_controls(ui: &mut Ui, origin: Pos2, style: &mut Appearance) {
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
