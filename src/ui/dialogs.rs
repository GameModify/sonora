//! Dialog hosting, positioning and applying edits shared by all settings windows.
mod controls;
mod network;
mod options;
mod speech;
#[cfg(test)]
mod tests;
use super::*;
pub(super) use controls::close_button;
use controls::{action, heading, label, surface, switch};
use network::ProxyCheck;
use options::appearance_controls;

const CONTENT_WIDTH: f32 = 452.;
fn sheet_size(network: bool) -> Vec2 {
    vec2(496., if network { 402. } else { 554. })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    Closed,
    Speech,
    Options,
    Network,
    Help,
}

#[derive(Default)]
pub(super) struct Preferences {
    check: ProxyCheck,
    native_open: Option<Dialog>,
    drag_offset: Vec2,
    options_pos: Option<Pos2>,
    speech_pos: Option<Pos2>,
    network_pos: Option<Pos2>,
    model: usize,
    speech: SpeechOptions,
    notify: bool,
    translation: bool,
    copied: bool,
}

impl Preferences {
    fn placement(&mut self, network: bool, options: bool) -> &mut Option<Pos2> {
        if options {
            &mut self.options_pos
        } else if network {
            &mut self.network_pos
        } else {
            &mut self.speech_pos
        }
    }
}
impl App {
    pub(super) fn open_network(&mut self) {
        self.draft = self.network.clone();
        if self.draft.kind == 0 {
            self.draft.remember = true;
        }
        self.network_error.clear();
        self.preferences.copied = false;
        self.preferences.check = Default::default();
        self.dialog = Dialog::Network;
    }

    fn save_preferences(&mut self) -> bool {
        if self.dialog == Dialog::Options {
            self.appearance = self.preview_style;
            self.appearance.save();
            return true;
        }
        if self.dialog == Dialog::Speech {
            self.speech = self.preferences.speech;
            self.notify = self.preferences.notify;
            store("speechDevice", self.speech.device.label());
            for (key, value) in [
                ("timestamps", self.speech.timestamps),
                ("beamSearch", self.speech.quality),
                ("notify", self.notify),
            ] {
                store(key, if value { "1" } else { "0" });
            }
            self.model = self.preferences.model;
            store("whisperModel", MODELS[self.model]);
            self.translate = self.preferences.translation;
            if self.translate {
                self.lang = 2;
                self.txt = true;
            }
        } else {
            if vault::apply(&self.draft).is_err() {
                self.network_error = "Ошибка сохранения".into();
                return false;
            }
            self.network = if self.draft.kind == 0 {
                Network::default()
            } else {
                self.draft.clone()
            };
            self.blocked = false;
            if self.local.is_none() {
                self.reset();
            }
        }
        true
    }
    pub(super) fn dialogs(&mut self, context: &Context) {
        if self.dialog == Dialog::Closed {
            self.preferences.native_open = None;
            return;
        }
        if context.input(|input| input.key_pressed(Key::Escape)) {
            self.dismiss();
            return;
        }
        if self.dialog == Dialog::Help {
            self.help(context);
            return;
        }
        let network = self.dialog == Dialog::Network;
        let options = self.dialog == Dialog::Options;
        if context.embed_viewports() {
            self.sheet(context, network, false);
            return;
        }
        let title = if options {
            "Настройки"
        } else if network {
            "Подключение"
        } else {
            "Распознавание и перевод"
        };
        let opening = self.preferences.native_open != Some(self.dialog);
        let mut builder = ViewportBuilder::default()
            .with_visible(!opening)
            .with_icon(self.window_icon.clone())
            .with_title(title)
            .with_inner_size(sheet_size(network || options))
            .with_resizable(false)
            .with_decorations(false)
            .with_taskbar(false);
        if opening {
            self.preferences.native_open = Some(self.dialog);
            if let Some(parent) = context.input(|input| input.viewport().inner_rect) {
                builder =
                    builder.with_position(parent.center() - sheet_size(network || options) * 0.5);
            }
            context.request_repaint_of(ViewportId::ROOT);
        }
        let focus = !opening && context.input(|input| input.pointer.any_pressed());
        context.show_viewport_immediate(ViewportId::from_hash_of(title), builder, |child, _| {
            if focus {
                child.send_viewport_cmd(ViewportCommand::Focus);
            }
            child
                .layer_painter(LayerId::background())
                .rect_filled(child.screen_rect(), 0, WHITE);
            if child
                .input(|input| input.viewport().close_requested() || input.key_pressed(Key::Escape))
            {
                self.dismiss();
            } else {
                self.sheet(child, network, true);
            }
            if self.dialog == Dialog::Closed {
                child.request_repaint_of(ViewportId::ROOT);
            }
        });
    }
    fn dismiss(&mut self) {
        self.preferences.native_open = None;
        self.preview_style = self.appearance;
        self.dialog = Dialog::Closed;
        self.draft = Network::default();
        self.preferences.check = Default::default();
    }
    fn sheet(&mut self, context: &Context, network: bool, native: bool) {
        let options = self.dialog == Dialog::Options;
        let key = if options {
            "appearance-sheet"
        } else if network {
            "network-sheet"
        } else {
            "speech-sheet"
        };
        let bounds = context.screen_rect();
        let limit = |point: Pos2| {
            point.clamp(
                bounds.min + vec2(6., 6.),
                bounds.max - sheet_size(network || options) - vec2(6., 6.),
            )
        };
        let position = if native {
            bounds.min
        } else {
            limit(
                self.preferences
                    .placement(network, options)
                    .unwrap_or(bounds.center() - sheet_size(network || options) * 0.5),
            )
        };
        let mut close = false;
        context.memory_mut(|memory| {
            memory.set_modal_layer(LayerId::new(Order::Foreground, Id::new(key)))
        });
        surface(
            context,
            key,
            position,
            sheet_size(network || options),
            |ui, origin| {
                let header = Rect::from_min_size(
                    origin - vec2(22., 0.),
                    vec2(
                        if network && self.draft.kind != 0 {
                            265.
                        } else {
                            sheet_size(network || options).x - 54.
                        },
                        58.,
                    ),
                );
                let drag = ui
                    .interact(header, ui.id().with("drag"), Sense::drag())
                    .on_hover_cursor(CursorIcon::Grab);
                if native
                    && drag.is_pointer_button_down_on()
                    && context.input(|input| input.pointer.primary_pressed())
                {
                    context.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if !native && drag.drag_started() {
                    let pressed = context
                        .input(|input| input.pointer.press_origin())
                        .unwrap_or(position);
                    self.preferences.drag_offset = pressed - position;
                }
                if !native && drag.dragged() {
                    if let Some(pointer) = drag.interact_pointer_pos() {
                        *self.preferences.placement(network, options) =
                            Some(limit(pointer - self.preferences.drag_offset));
                    }
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    ui.ctx().request_repaint();
                }
                let title = if options {
                    "Настройки"
                } else if network {
                    "Подключение"
                } else {
                    "Распознавание и перевод"
                };
                ui.painter().text(
                    origin + vec2(0., 29.),
                    Align2::LEFT_CENTER,
                    title,
                    heading((size(ui) + 6.).clamp(19., 24.)),
                    INK,
                );
                close = close_button(ui, origin + vec2(446., 29.));
                let extra = if network || options { 0. } else { 152. };
                for offset in [57., 331. + extra] {
                    ui.painter().hline(
                        origin.x..=origin.x + CONTENT_WIDTH,
                        origin.y + offset,
                        Stroke::new(1.0_f32, ui.visuals().widgets.inactive.bg_stroke.color),
                    );
                }
                if options {
                    appearance_controls(ui, origin, &mut self.preview_style);
                } else if network {
                    self.network_controls(ui, origin);
                } else {
                    self.preferences.speech_controls(ui, origin, &self.adapter);
                }
                let valid = !network || self.draft.value().is_ok();
                if network {
                    let notice = if !self.network_error.is_empty() {
                        &self.network_error
                    } else if let Some(ok) = self.preferences.check.result {
                        if ok {
                            "YouTube доступен"
                        } else {
                            "Нет связи с YouTube"
                        }
                    } else if !valid && (self.draft.server.is_empty() || self.draft.port.is_empty())
                    {
                        "Введите адрес и порт"
                    } else if !valid {
                        "Проверьте данные"
                    } else if (self.draft.kind == 0 || !self.draft.remember)
                        && (self.network.remember || self.blocked)
                    {
                        "Прокси будет удалён"
                    } else if self.draft.kind == 1 {
                        "DNS через прокси"
                    } else {
                        ""
                    };
                    label(
                        ui,
                        origin + vec2(0., 366.),
                        notice,
                        if (!valid && !self.draft.server.is_empty() && !self.draft.port.is_empty())
                            || self.preferences.check.result == Some(false)
                            || !self.network_error.is_empty()
                        {
                            Color32::DARK_RED
                        } else {
                            MUTED
                        },
                    );
                }
                close |= action(
                    ui,
                    origin + vec2(215., 348. + extra),
                    102.,
                    "Отмена",
                    false,
                    true,
                );
                if action(
                    ui,
                    origin + vec2(327., 348. + extra),
                    125.,
                    "Применить",
                    true,
                    valid,
                ) {
                    close = self.save_preferences();
                }
            },
        );
        if close {
            self.dismiss();
        }
    }
}
