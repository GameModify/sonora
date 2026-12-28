use super::*;
impl App {
    pub(super) fn dialogs(&mut self, context: &Context) {
        if self.dialog == 0 {
            return;
        }
        let mut open = true;
        let mut close = false;
        let net = self.dialog == 2;
        Window::new(if net{"Подключение"}else{"Распознавание и перевод"}).anchor(Align2::CENTER_CENTER,[0.,0.]).open(&mut open).collapsible(false).resizable(false).default_width(456.).show(context,|ui|{
 ui.set_width(456.);
 if net{
 let proxy=&mut self.draft;
 combo(ui,"proxy",450.,&mut proxy.kind,&["Windows · системная маршрутизация","SOCKS5 · DNS через прокси","HTTP","HTTPS"]);
 ui.label("Для VPN добавьте Sonora.exe в правила вашего VPN-клиента. Подключение контролирует клиент.");
 if ui.button("Копировать путь к Sonora.exe").clicked(){context.copy_text(std::env::current_exe().unwrap().display().to_string());}
 ui.add_enabled_ui(proxy.kind>0,|ui|{
 ui.horizontal(|ui|{edit(ui,&mut proxy.server,324.,"Сервер");edit(ui,&mut proxy.port,112.,"Порт");});
 ui.horizontal(|ui|{edit(ui,&mut proxy.user,214.,"Логин");ui.add(TextEdit::singleline(&mut proxy.password).password(true).hint_text("Пароль").desired_width(200.).margin(Margin::symmetric(11,9)));});
 });
 ui.label("Прокси действует только до закрытия приложения.");
 if proxy.value().is_err(){ui.colored_label(Color32::DARK_RED,"Проверьте адрес и порт.");}
 let selected=proxy.clone();ui.horizontal(|ui|{if button(ui,"Отмена",128.,false).clicked(){close=true;}
 if button(ui,"Применить",165.,true).clicked()&&selected.value().is_ok(){self.network=selected.clone();if self.local.is_none(){self.reset();}close=true;}});
 }else{
 ui.label("Whisper обрабатывает звук на компьютере. Модели установлены. Выбор сохраняется.");
 for(index,description)in ["Tiny    ·    Быстрая проверка, 78 МБ","Base    ·    Баланс скорости и качества, 148 МБ","Small    ·    Более детально, 488 МБ"].iter().enumerate(){if ui.selectable_value(&mut self.model,index,*description).clicked(){store("whisperModel",MODELS[index]);}}
 ui.separator();ui.label("Выберите язык исходной речи или оставьте «Авто». TXT содержит текст без таймкодов. Проверьте числа, имена и термины.");
 if ui.checkbox(&mut self.translate,"Перевод с английского на русский").changed()&&self.translate{self.lang=2;self.txt=true;}
 ui.label("При переводе сохраняются исходный TXT и отдельный .ru.txt. Перевод отключится при смене языка или перезапуске.");
 if button(ui,"Готово",150.,true).clicked(){close=true;}
 }
 });
        if close || !open {
            self.dialog = 0;
        }
    }
}
