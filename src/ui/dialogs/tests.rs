use super::controls::action_label;
use super::*;
fn render(context: &Context, app: &mut App, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(850., 598.))),
        events,
        ..Default::default()
    };
    context.run(input, |context| app.dialogs(context))
}
fn button(pos: Pos2, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    ]
}
fn click(context: &Context, app: &mut App, pos: Pos2) {
    for pressed in [true, false] {
        render(context, app, button(pos, pressed));
    }
}
fn setup() -> (Context, App) {
    let context = Context::default();
    let app = App::with_settings(
        &context,
        String::new(),
        "Base".into(),
        false,
        Network::default(),
    );
    (context, app)
}
#[test]
fn network_sheet_stays_in_place_until_dragged() {
    let (context, mut app) = setup();
    app.dialog = Dialog::Network;
    let output = render(&context, &mut app, vec![]);
    assert!(output.shapes.len() > 10);
    let bounds = || context.memory(|memory| memory.area_rect(Id::new("network-sheet")).unwrap());
    let initial = bounds();
    for kind in [1, 2, 3, 0] {
        click(&context, &mut app, pos2(253. + 115. * kind as f32, 214.));
        render(&context, &mut app, vec![]);
        assert_eq!(app.draft.kind, kind);
        assert_eq!(bounds(), initial);
    }
    let start = pos2(360., 125.);
    let end = pos2(430., 160.);
    render(&context, &mut app, button(start, true));
    render(&context, &mut app, vec![Event::PointerMoved(end)]);
    render(&context, &mut app, button(end, false));
    assert_eq!(bounds().min, initial.min + (end - start));
    click(&context, &mut app, pos2(715., 162.));
    assert!(app.dialog == Dialog::Closed);
}
#[test]
fn help_ignores_opening_release_and_closes_on_next_outside_press() {
    let (context, mut app) = setup();
    let outside = pos2(740., 510.);
    render(&context, &mut app, button(outside, true));
    app.dialog = Dialog::Help;
    render(&context, &mut app, button(outside, false));
    assert!(app.dialog == Dialog::Help);
    render(&context, &mut app, button(outside, true));
    assert!(app.dialog == Dialog::Closed);
}
#[test]
fn help_opens_speech_and_cancel_discards_edits() {
    let (context, mut app) = setup();
    app.dialog = Dialog::Help;
    render(&context, &mut app, vec![]);
    click(&context, &mut app, pos2(540., 448.));
    assert!(app.dialog == Dialog::Speech);
    render(&context, &mut app, vec![]);
    click(&context, &mut app, pos2(330., 245.));
    click(&context, &mut app, pos2(630., 300.));
    assert_eq!(app.preferences.model, 2);
    assert!(app.preferences.translation);
    click(&context, &mut app, pos2(450., 542.));
    assert!(app.dialog == Dialog::Closed);
    assert_eq!(app.model, 1);
    assert!(!app.translate);
}
#[test]
fn tahoma_caption_keeps_a_gap_and_fits_the_font_button() {
    for font in 0..appearance::FONTS.len() {
        let ctx = Context::default();
        Appearance {
            font,
            ..Appearance::default()
        }
        .apply(&ctx, true);
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                for size in [14., 17.] {
                    for face in [FontId::proportional(size), heading(size)] {
                        let text = action_label(ui, "Tahoma", face, INK);
                        let glyphs = &text.rows[0].glyphs;
                        assert_eq!(text.text(), "Tahoma");
                        assert!(glyphs[1].pos.x >= glyphs[0].size().x);
                        assert!(text.size().x < 132.);
                    }
                }
            });
        });
    }
}
#[test]
fn options_preview_is_reversible() {
    let (context, mut app) = setup();
    app.dialog = Dialog::Options;
    render(&context, &mut app, vec![]);
    click(&context, &mut app, pos2(270., 208.));
    click(&context, &mut app, pos2(485., 286.));
    click(&context, &mut app, pos2(425., 362.));
    click(&context, &mut app, pos2(630., 407.));
    assert_eq!(
        app.preview_style,
        Appearance {
            font: 0,
            size: 17,
            theme: 1,
            animations: false
        }
    );
    app.preview_style.apply(&context, true);
    render(&context, &mut app, vec![]);
    assert_eq!(context.style().text_styles[&TextStyle::Body].size, 17.);
    click(&context, &mut app, pos2(450., 466.));
    assert_eq!(app.preview_style, Appearance::default());
    assert!(app.dialog == Dialog::Closed);
}
#[test]
fn font_size_range_and_reset() {
    let (context, mut app) = setup();
    assert_eq!(appearance::FONTS[app.appearance.font], "Segoe UI");
    assert_eq!(app.appearance.size, 14);
    assert_eq!(app.appearance.theme, 0);
    app.dialog = Dialog::Options;
    render(&context, &mut app, vec![]);
    for (x, expected) in [(230., 6), (558., 20), (417., 14), (229., 6)] {
        click(&context, &mut app, pos2(x, 286.));
        assert_eq!(app.preview_style.size, expected);
    }
    click(&context, &mut app, pos2(282., 464.));
    assert_eq!(app.preview_style, Appearance::default());
}

#[test]
fn slider_drag_updates_the_preview() {
    let (context, mut app) = setup();
    app.dialog = Dialog::Options;
    render(&context, &mut app, vec![]);
    render(&context, &mut app, button(pos2(416., 286.), true));
    render(
        &context,
        &mut app,
        vec![Event::PointerMoved(pos2(558., 286.))],
    );
    assert_eq!(app.preview_style.size, 20);
    render(&context, &mut app, button(pos2(558., 286.), false));
    assert_eq!(app.appearance.size, 14);
}

#[test]
fn motion_interpolates_and_can_be_disabled() {
    let context = Context::default();
    let mut amount = 0.;
    let mut render = |time, enabled, animate| {
        let _ = context.run(
            RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.style_mut().animation_time = if animate { 0.14 } else { 0. };
                    amount = appearance::motion(ui, Id::new("test-switch"), enabled);
                });
            },
        );
        amount
    };
    assert_eq!(render(0., false, true), 0.);
    let halfway = render(0.06, true, true);
    assert!(halfway > 0. && halfway < 1.);
    assert_eq!(render(0.4, true, true), 1.);
    assert_eq!(render(0.41, false, false), 0.);
}
