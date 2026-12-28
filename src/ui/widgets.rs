use super::{GREEN, INK, WHITE};
use eframe::egui::*;
pub(super) fn button(ui: &mut Ui, name: &str, width: f32, on: bool) -> Response {
    ui.add_sized(
        [width, 37.],
        Button::new(
            RichText::new(name)
                .color(if on { WHITE } else { INK })
                .strong(),
        )
        .fill(if on { GREEN } else { WHITE })
        .corner_radius(8),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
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
        ui.spacing_mut().button_padding = vec2(12., 8.);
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
    ui.add(
        TextEdit::singleline(value)
            .desired_width((width - 24.).max(18.))
            .margin(Margin::symmetric(11, 9))
            .hint_text(hint),
    )
}
pub(super) fn short(value: &str, limit: usize) -> String {
    if value.chars().count() > limit {
        format!("{}…", value.chars().take(limit - 1).collect::<String>())
    } else {
        value.into()
    }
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
