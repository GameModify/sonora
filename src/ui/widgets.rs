use super::{appearance, INK, WHITE};
use eframe::egui::*;

pub(super) fn button(ui: &mut Ui, name: &str, width: f32, on: bool) -> Response {
    control(ui, name, vec2(width, 37.), on, None)
}
pub(super) fn mode_button(ui: &mut Ui, name: &str, width: f32, selected: bool) -> Response {
    control(ui, name, vec2(width, 36.), false, Some(selected))
}
fn control(
    ui: &mut Ui,
    name: &str,
    dimensions: Vec2,
    primary: bool,
    selected: Option<bool>,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(dimensions, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    let hovered = response.hovered() || response.has_focus();
    let hover = appearance::motion(ui, response.id.with("hover"), hovered);
    let active = selected == Some(true);
    let tint = appearance::tint(ui);
    let accent = appearance::accent(ui);
    let base = if primary || active {
        accent
    } else if selected.is_some() {
        ui.visuals().panel_fill
    } else {
        WHITE
    };
    let hot = if primary || active {
        accent.lerp_to_gamma(INK, 0.25)
    } else {
        tint
    };
    let border = if primary || active {
        accent
    } else {
        ui.visuals().widgets.inactive.bg_stroke.color
    };
    let fill = if response.is_pointer_button_down_on() {
        hot.lerp_to_gamma(accent, 0.2)
    } else {
        base.lerp_to_gamma(hot, hover)
    };
    let line: f32 = if hovered || active { 1.5 } else { 1. };
    ui.painter().rect(
        rect,
        8,
        fill,
        Stroke::new(line, border.lerp_to_gamma(accent, hover)),
        StrokeKind::Inside,
    );
    let text = if primary || active { WHITE } else { INK };
    let mut font = TextStyle::Button.resolve(ui.style());
    let painter = ui.painter();
    while font.size > 12.
        && painter
            .layout_no_wrap(name.into(), font.clone(), text)
            .size()
            .x
            > dimensions.x - 12.
    {
        font.size -= 1.;
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, name, font, text);
    response.on_hover_cursor(CursorIcon::PointingHand)
}
pub(super) fn combo<OptionLabel: AsRef<str>>(
    ui: &mut Ui,
    id: &str,
    width: f32,
    selection: &mut usize,
    options: &[OptionLabel],
) -> bool {
    let mut changed = false;
    let label = options
        .get(*selection)
        .map(|value| value.as_ref())
        .unwrap_or("После получения ссылки");
    ui.add_enabled_ui(!options.is_empty(), |ui| {
        ui.spacing_mut().interact_size.y = 36.;
        ui.spacing_mut().button_padding = vec2(
            10.,
            (18. - ui.text_style_height(&TextStyle::Body) * 0.5).max(3.),
        );
        let field = ComboBox::from_id_salt(id)
            .width(width)
            .height(230.)
            .selected_text(label)
            .show_ui(ui, |ui| {
                ui.set_min_width((width - 18.).max(40.));
                for (index, value) in options.iter().enumerate() {
                    let row = ui.selectable_label(*selection == index, value.as_ref());
                    #[cfg(test)]
                    targets::remember(value.as_ref(), row.rect.center());
                    if row.clicked() {
                        *selection = index;
                        changed = true;
                    }
                }
            });
        #[cfg(test)]
        targets::remember(id, field.response.rect.center());
        let _ = field;
    });
    changed
}
pub(super) fn edit(ui: &mut Ui, value: &mut String, width: f32, hint: &str) -> Response {
    let padding = ((37. - ui.text_style_height(&TextStyle::Body)) * 0.5).round() as i8;
    let response = ui.add(
        TextEdit::singleline(value)
            .desired_width((width - 24.).max(18.))
            .margin(Margin::symmetric(11, padding))
            .hint_text(hint),
    );
    edit_menu(response, value, false)
}
pub(super) fn short(value: &str, limit: usize) -> String {
    let length = value.chars().count();
    if length <= limit {
        return value.to_owned();
    }
    let tail = limit.div_ceil(3);
    let prefix = value
        .chars()
        .take(limit.saturating_sub(tail + 1))
        .collect::<String>();
    let suffix = value.chars().skip(length - tail).collect::<String>();
    format!("{}…{}", prefix.trim_end(), suffix.trim_start())
}
#[test]
fn short_names_keep_the_end() {
    assert_eq!(short("документ (2)", 9), "докум…(2)");
    assert_eq!(short("dddd", 6), "dddd");
}

pub(super) fn network_button(ui: &mut Ui, caption: &str, enabled: bool) -> Response {
    if !enabled {
        return button(
            ui,
            caption,
            if caption == "Сеть" { 86. } else { 150. },
            false,
        );
    }
    let (area, response) = ui.allocate_exact_size(vec2(122., 37.), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        area,
        8,
        if response.hovered() {
            appearance::tint(ui).lerp_to_gamma(appearance::accent(ui), 0.15)
        } else {
            appearance::tint(ui)
        },
    );
    let origin = area.left_center() + vec2(23., 0.);
    let accent = appearance::accent(ui);
    painter.circle_filled(origin, 13., accent.linear_multiply(0.1));
    let line = Stroke::new(2_f32, accent);
    painter.circle_stroke(origin + vec2(3.5, -3.5), 4.3, line);
    painter.line_segment([origin + vec2(0.5, -0.5), origin + vec2(-7., 7.)], line);
    painter.line_segment([origin + vec2(-5., 5.), origin + vec2(-2., 8.)], line);
    painter.line_segment([origin + vec2(-2., 2.), origin + vec2(0., 4.)], line);
    painter.text(
        area.center() + vec2(11., 0.),
        Align2::CENTER_CENTER,
        caption,
        TextStyle::Body.resolve(ui.style()),
        appearance::accent(ui),
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub(super) fn field_label(ui: &mut Ui, caption: &str, width: f32) {
    let (area, _) = ui.allocate_exact_size(vec2(width, 22.), Sense::hover());
    ui.painter().text(
        area.left_center(),
        Align2::LEFT_CENTER,
        caption,
        TextStyle::Body.resolve(ui.style()),
        INK,
    );
}
pub(super) fn folder_path(ui: &mut Ui, path: &str, width: f32) {
    let (area, response) = ui.allocate_exact_size(vec2(width, 37.), Sense::hover());
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    painter.rect_filled(area, 8, ui.visuals().panel_fill);
    let font = TextStyle::Body.resolve(ui.style());
    let mut low = 4;
    let mut high = path.chars().count();
    while low < high {
        let middle = (low + high).div_ceil(2);
        if painter
            .layout_no_wrap(short(path, middle), font.clone(), INK)
            .size()
            .x
            <= width - 24.
        {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let caption = short(path, low);
    if caption != path {
        response.on_hover_text(path);
    }
    painter.text(
        area.left_center() + vec2(12., 0.),
        Align2::LEFT_CENTER,
        caption,
        font,
        INK,
    );
}

pub(super) fn edit_menu(mut response: Response, value: &mut String, password: bool) -> Response {
    use eframe::egui::text::{CCursor, CCursorRange};
    let mut state = TextEdit::load_state(&response.ctx, response.id).unwrap_or_default();
    let length = value.chars().count();
    let selection = state
        .cursor
        .char_range()
        .map(|range| {
            range.primary.index.min(range.secondary.index)
                ..range.primary.index.max(range.secondary.index)
        })
        .unwrap_or(length..length);
    let from = selection.start.min(length);
    let to = selection.end.min(length);
    let mut cursor = None;
    let mut replacement = None;
    response.context_menu(|ui| {
        ui.set_min_width(154.);
        for caption in ["Вырезать", "Копировать", "Вставить", "Выделить всё"]
        {
            let enabled = match caption {
                "Вырезать" | "Копировать" => !password && from < to,
                "Выделить всё" => length > 0,
                _ => true,
            };
            if ui.add_enabled(enabled, Button::new(caption)).clicked() {
                match caption {
                    "Вырезать" | "Копировать" => {
                        let selected: String = value.chars().skip(from).take(to - from).collect();
                        if arboard::Clipboard::new()
                            .and_then(|mut clip| clip.set_text(selected))
                            .is_ok()
                            && caption == "Вырезать"
                        {
                            replacement = Some(String::new());
                        }
                    }
                    "Вставить" => {
                        if let Ok(text) =
                            arboard::Clipboard::new().and_then(|mut clip| clip.get_text())
                        {
                            replacement = Some(text.lines().collect::<Vec<_>>().join(" "));
                        }
                    }
                    _ => cursor = Some(CCursorRange::two(CCursor::new(0), CCursor::new(length))),
                }
                ui.close_menu();
            }
        }
    });
    if let Some(insert) = replacement {
        let prefix: String = value.chars().take(from).collect();
        let suffix: String = value.chars().skip(to).collect();
        *value = format!("{prefix}{insert}{suffix}");
        cursor = Some(CCursorRange::one(CCursor::new(
            from + insert.chars().count(),
        )));
        response.mark_changed();
    }
    if let Some(range) = cursor {
        state.cursor.set_char_range(Some(range));
        state.store(&response.ctx, response.id);
        response.request_focus();
        response.ctx.request_repaint();
    }
    response
}

#[cfg(test)]
mod targets {
    use super::*;
    use std::{cell::RefCell, collections::HashMap};
    thread_local! {static POINTS: RefCell<HashMap<String,Pos2>>=RefCell::new(HashMap::new());}
    pub(super) fn remember(key: &str, position: Pos2) {
        POINTS.with(|map| map.borrow_mut().insert(key.to_owned(), position));
    }
    fn position(key: &str) -> Pos2 {
        POINTS.with(|map| map.borrow()[key])
    }
    fn check(id: &str, options: &[&str], target: usize) {
        let context = Context::default();
        let mut selected = 0;
        let mut render = |events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(820., 620.))),
                events,
                ..Default::default()
            };
            let _ = context.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    combo(ui, id, 280., &mut selected, options);
                });
            });
        };
        render(vec![]);
        render(vec![]);
        for key in [id, options[target]] {
            let pos = position(key);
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
            render(vec![]);
            render(vec![]);
        }
        assert_eq!(
            selected,
            target,
            "selection of {key}",
            key = options[target]
        );
    }
    #[test]
    fn clicks_survive_repaint() {
        use crate::engine::{AUDIO, LANG, VIDEO};
        check("video", &VIDEO, 1);
        check("audio", &AUDIO, 1);
        check("extra", &AUDIO, 1);
        check("quality", &["1080p", "720p", "480p"], 2);
        check("lang", &LANG, 2);
    }
}
