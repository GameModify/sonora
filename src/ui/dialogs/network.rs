use super::*;
#[derive(Default)]
pub(super) struct ProxyCheck {
    pending: Option<thread::JoinHandle<bool>>,
    pub(super) result: Option<bool>,
}
impl ProxyCheck {
    fn draw(&mut self, ui: &mut Ui, origin: Pos2, proxy: &Network) {
        if self.pending.as_ref().is_some_and(|job| job.is_finished()) {
            self.result = self.pending.take().map(|job| job.join().unwrap_or(false));
        }
        let running = self.pending.is_some();
        let address = proxy.value();
        if action(
            ui,
            origin + vec2(247., 10.),
            166.,
            if running {
                "Проверка…"
            } else {
                "Проверить прокси"
            },
            false,
            !running && address.is_ok(),
        ) {
            if let Ok(url) = address {
                self.result = None;
                self.pending = Some(thread::spawn(move || check_proxy(&url).is_ok()));
            }
        }
        if self.pending.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }
}
fn editor(
    ui: &mut Ui,
    position: Pos2,
    width: f32,
    title: &str,
    value: &mut String,
    password: bool,
) {
    label(ui, position + vec2(0., 10.), title, MUTED);
    let bounds = Rect::from_min_size(position + vec2(0., 26.), vec2(width, 38.));
    let response = ui.put(
        bounds,
        TextEdit::singleline(value)
            .id_salt(title)
            .password(password)
            .margin(Margin::symmetric(10, 8))
            .desired_width(width - 22.),
    );
    widgets::edit_menu(response, value, password);
}
impl App {
    pub(super) fn network_controls(&mut self, ui: &mut Ui, origin: Pos2) {
        let proxy = &mut self.draft;
        let before = proxy.clone();
        label(ui, origin + vec2(0., 77.), "Способ подключения", MUTED);
        for (index, caption) in ["Windows", "SOCKS5", "HTTP", "HTTPS"].iter().enumerate() {
            let area =
                Rect::from_min_size(origin + vec2(index as f32 * 115., 98.), vec2(107., 37.));
            let response = ui
                .interact(area, ui.id().with(index), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() {
                proxy.kind = index;
                self.network_error.clear();
            }
            let selected = proxy.kind == index;
            let fill = if response.hovered() {
                tint(ui).lerp_to_gamma(accent(ui), 0.08)
            } else if selected {
                tint(ui)
            } else {
                WHITE
            };
            ui.painter().rect(
                area,
                8,
                fill,
                Stroke::new(
                    1.0_f32,
                    if selected || response.hovered() {
                        accent(ui)
                    } else {
                        ui.visuals().widgets.inactive.bg_stroke.color
                    },
                ),
                StrokeKind::Inside,
            );
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                *caption,
                heading(size(ui).min(17.)),
                if selected { accent(ui) } else { INK },
            );
        }
        if proxy.kind == 0 {
            ui.painter().text(
                origin + vec2(0., 167.),
                Align2::LEFT_CENTER,
                "Системная маршрутизация",
                heading(16.),
                INK,
            );
            label(
                ui,
                origin + vec2(0., 194.),
                "Sonora использует текущее подключение Windows.",
                MUTED,
            );
            label(
                ui,
                origin + vec2(0., 227.),
                "Для раздельного VPN добавьте Sonora.exe в список",
                MUTED,
            );
            label(
                ui,
                origin + vec2(0., 246.),
                "приложений вашего VPN-клиента.",
                MUTED,
            );
            if action(
                ui,
                origin + vec2(0., 271.),
                285.,
                if self.preferences.copied {
                    "Путь скопирован"
                } else {
                    "Копировать путь к Sonora.exe"
                },
                false,
                true,
            ) {
                if let Ok(path) = std::env::current_exe() {
                    ui.ctx().copy_text(path.display().to_string());
                    self.preferences.copied = true;
                }
            }
        } else {
            editor(
                ui,
                origin + vec2(0., 150.),
                325.,
                "Адрес сервера",
                &mut proxy.server,
                false,
            );
            editor(
                ui,
                origin + vec2(337., 150.),
                115.,
                "Порт",
                &mut proxy.port,
                false,
            );
            editor(
                ui,
                origin + vec2(0., 221.),
                220.,
                "Логин",
                &mut proxy.user,
                false,
            );
            editor(
                ui,
                origin + vec2(232., 221.),
                220.,
                "Пароль",
                &mut proxy.password,
                true,
            );
            switch(
                ui,
                origin + vec2(0., 293.),
                "Запомнить на этом компьютере",
                &mut proxy.remember,
            );
        }
        if *proxy != before {
            self.preferences.check = ProxyCheck::default();
        }
        if proxy.kind != 0 {
            self.preferences.check.draw(ui, origin, proxy);
        }
    }
}
