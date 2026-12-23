use crate::{
    App,
    desktop::{Desktop, Event},
    shortcuts::{ACTIONS, Action, Preferences, Shortcut},
};
use aspa::pipeline::Mode;
use eframe::egui::{self, Context, Key, RichText};

pub enum Notice {
    Theme,
    Read,
    Occupied(String),
    Tray,
    Desktop,
}

impl Notice {
    pub fn message(&self, lang: usize) -> String {
        match self {
            Self::Theme => ["Não foi possível salvar o tema.", "Could not save the theme.", "Не удалось сохранить тему."][lang].into(),
            Self::Read => [
                "O Aspa não carregou seus atalhos. Confira as teclas em Atalhos e clique em Salvar.",
                "Couldn’t load your settings. Open Shortcuts, check the keys and click Save.",
                "Не удалось загрузить настройки. Откройте «Клавиши», проверьте сочетания и нажмите «Сохранить».",
            ][lang].into(),
            Self::Occupied(keys) => format!("{keys} — {}", [
                "só funciona no Aspa. Escolha outra combinação em Atalhos.",
                "only available in the Aspa window. Choose different keys in Shortcuts.",
                "доступны только в окне Aspa. Выберите другие сочетания в разделе «Клавиши».",
            ][lang]),
            Self::Tray => [
                "O ícone da bandeja não apareceu. Minimize a janela para manter o Aspa aberto.",
                "The tray icon is unavailable. Minimize the window to keep Aspa running.",
                "Значок в трее недоступен. Сверните окно, чтобы Aspa продолжал работать.",
            ][lang].into(),
            Self::Desktop => [
                "A bandeja e os atalhos globais não estão disponíveis. Feche e abra o Aspa de novo.",
                "The tray and global shortcuts are unavailable. Close Aspa and reopen it.",
                "Трей и глобальные клавиши недоступны. Закройте Aspa и запустите снова.",
            ][lang].into(),
        }
    }
}

#[derive(Default)]
pub struct Background {
    pub prefs: Preferences,
    desktop: Option<Desktop>,
    draft: Option<Preferences>,
    capture: Option<Action>,
    error: String,
    pub notice: Option<Notice>,
}
impl Background {
    pub fn install(cc: &eframe::CreationContext<'_>, locale: usize) -> Self {
        let mut state = Self::default();
        match Preferences::path().and_then(|path| Preferences::load(&path)) {
            Ok(p) => state.prefs = p,
            Err(_) => {
                state.prefs.global = false;
                state.notice = Some(Notice::Read);
            }
        }
        match Desktop::attach(cc, locale) {
            Ok(mut desktop) => {
                #[cfg(target_os = "linux")]
                {
                    state.prefs.global &= desktop.global_available();
                    state.prefs.background &= desktop.tray;
                }
                let blocked = desktop.start_keys(&state.prefs);
                if !blocked.is_empty() {
                    state.notice = Some(Notice::Occupied(blocked.join(", ")));
                }
                #[cfg(windows)]
                if !desktop.tray {
                    state.notice = Some(Notice::Tray);
                }
                desktop.configure(&state.prefs);
                state.desktop = Some(desktop);
            }
            Err(_) => state.notice = Some(Notice::Desktop),
        }
        state
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn open(&mut self) {
        self.draft = Some(self.prefs.clone());
        self.error.clear();
        self.capture = None;
    }
    fn cancel(&mut self) {
        self.draft = None;
        self.capture = None;
        self.error.clear();
    }
    pub fn label(&self, a: Action, name: &str) -> (String, String) {
        if let Some(k) = self.prefs.keys[a as usize] {
            let hint = format!("{name}  {k}");
            return (
                if k.mods == 0 {
                    hint.clone()
                } else {
                    name.into()
                },
                hint,
            );
        }
        (name.into(), name.into())
    }
    fn key(&mut self, k: Shortcut, focused: bool) -> Option<Action> {
        if self.editing() {
            if focused && let Some(a) = self.capture.take() {
                self.draft.as_mut().unwrap().keys[a as usize] = Some(k);
                self.error.clear();
            }
            return None;
        }
        ACTIONS
            .into_iter()
            .find(|a| self.prefs.keys[*a as usize] == Some(k))
    }
    fn settings(&mut self, ctx: &Context, l: usize) {
        let colors = crate::theme::palette(ctx.style().visuals.dark_mode);
        let Some(draft) = &mut self.draft else {
            return;
        };
        let tr = |s: [&'static str; 3]| s[l];
        let mut save = false;
        let mut cancel = false;
        let screen = ctx.screen_rect();
        egui::Modal::new("shortcut-dialog".into()).frame(egui::Frame::window(&ctx.style()).inner_margin(17)).show(ctx,|ui|{
        let width=(screen.width()-60.).min(452.);
        ui.set_width(width);
        ui.heading(tr(["Atalhos e segundo plano","Shortcuts and background","Клавиши и фоновый режим"]));
        ui.add_space(4.);
        egui::ScrollArea::vertical().max_height((screen.height()-155.).max(140.)).show(ui,|ui|{
            #[cfg(windows)]
            ui.checkbox(&mut draft.background,tr(["Ao fechar, manter o Aspa na bandeja","Keep Aspa in the tray on close","При закрытии оставлять Aspa в трее"]));
            #[cfg(target_os="linux")]
            if self.desktop.as_ref().is_some_and(|d| d.tray) {
                ui.checkbox(&mut draft.background,tr(["Minimizar ao fechar","Minimize on close","Сворачивать при закрытии"]));
            } else {
                ui.label(tr(["Sem bandeja. Minimize para manter o Aspa aberto.","No tray available. Minimize to keep Aspa running.","Нет системного трея. Сверните окно для работы в фоне."]));
                draft.background=false;
            }
            #[cfg(target_os="linux")]
            if !self.desktop.as_ref().is_some_and(|d| d.global_available()) {
                draft.global=false;
                ui.label(tr(["Nesta sessão, os atalhos funcionam só no Aspa.","In this session shortcuts work only inside Aspa.","В этом сеансе сочетания работают только в Aspa."]));
            } else {
                ui.checkbox(&mut draft.global,tr(["Usar atalhos em outros aplicativos","Use shortcuts in other apps","Использовать клавиши в других приложениях"]));
            }
            #[cfg(windows)]
            ui.checkbox(&mut draft.global,tr(["Usar atalhos em outros aplicativos","Use shortcuts in other apps","Использовать клавиши в других приложениях"]));
            ui.label(RichText::new(tr(["Clique em um atalho e pressione a nova combinação. Use F1 a F11 ou Ctrl/Alt com uma letra ou número.","Click a shortcut and press a combination. Use F1–F11 or Ctrl/Alt with a letter or number.","Нажмите на комбинацию и задайте новую. F1–F11 или Ctrl/Alt с буквой или цифрой."])).size(14.).color(colors.muted));
            ui.add_space(4.);
            for a in ACTIONS{
                ui.push_id(a as usize,|ui|ui.horizontal(|ui|{
                    let key=&mut draft.keys[a as usize];
                    let active=self.capture==Some(a);
                    let text=if active{tr(["Pressione…","Press keys…","Нажмите…"]).to_owned()}
                        else{key.map(|k|k.to_string()).unwrap_or_else(||"—".into())};
                    ui.add_sized([(width-202.).max(102.),34.],egui::Label::new(a.title(l)).wrap());
                    let size=(ui.available_width()-44.).max(84.);
                    let b=egui::Button::new(RichText::new(text).size(14.).color(if active{colors.surface}else{colors.teal})).fill(if active{colors.teal}else{colors.tint}).corner_radius(7);
                    if ui.add_sized([size,34.],b).clicked(){
                        self.capture=if active{None}else{Some(a)};self.error.clear();
                    }
                    if ui.add_enabled(key.is_some(),egui::Button::new("×")).on_hover_text(tr(["Remover atalho","Clear shortcut","Убрать"])).clicked(){
                        *key=None;self.capture=None;self.error.clear();
                    }
                }));
            }
            ui.add_space(3.);
            ui.label(RichText::new(tr(["Enter lê a tradução. Shift + Enter pula uma linha. Esc cancela.","Enter reads the translation aloud. Shift + Enter adds a line. Esc cancels.","Enter — озвучить, Shift + Enter — новая строка. Esc — отмена."])).color(colors.muted).size(13.5));
        });
        ui.separator();
        if !self.error.is_empty(){ui.colored_label(colors.red,&self.error);}
        ui.horizontal_wrapped(|ui|{
            if ui.button(tr(["Restaurar","Reset","Сбросить"])).clicked(){*draft=Preferences::default();self.capture=None;self.error.clear();}
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                let b=egui::Button::new(RichText::new(tr(["Salvar","Save","Сохранить"])).color(colors.surface)).fill(colors.teal).corner_radius(7);
                save=ui.add_enabled(self.capture.is_none(),b).clicked();
                cancel=ui.button(tr(["Cancelar","Cancel","Отмена"])).clicked();
            });
        });
    });
        if cancel {
            self.cancel();
        } else if save {
            if let Some(k) = draft.duplicate() {
                self.error = format!(
                    "{} · {k}",
                    tr([
                        "Duas ações usam o mesmo atalho. Escolha outra combinação",
                        "Two actions share a shortcut. Change one of them",
                        "Для двух действий выбрано одно сочетание. Измените одно из них"
                    ])
                );
                return;
            }
            let result = if let Some(d) = &mut self.desktop {
                d.apply(draft, || draft.save(&Preferences::path()?))
            } else if draft.global || draft.background {
                self.error = Notice::Desktop.message(l);
                return;
            } else {
                Preferences::path().and_then(|path| draft.save(&path))
            };
            match result {
                Ok(()) => {
                    self.prefs = draft.clone();
                    self.notice = if cfg!(windows) && self.desktop.as_ref().is_some_and(|d| !d.tray)
                    {
                        Some(Notice::Tray)
                    } else {
                        None
                    };
                    self.cancel();
                }
                Err(e) => {
                    self.error = if let Some(key) = e.downcast_ref::<Shortcut>() {
                        format!(
                            "{key} — {}",
                            tr([
                                "esse atalho não está disponível. Escolha outra combinação.",
                                "shortcut unavailable. Choose another combination.",
                                "сочетание недоступно. Выберите другое.",
                            ])
                        )
                    } else {
                        tr([
                            "O Aspa não salvou os atalhos. Confira o espaço em disco e a permissão de escrita na sua pasta.",
                            "Couldn’t save changes. Check your disk space and write access to your user folder.",
                            "Не удалось сохранить изменения. Проверьте место на диске и права записи в папку пользователя.",
                        ]).into()
                    };
                }
            }
        }
    }
}
impl App {
    fn shortcut(&mut self, a: Action) {
        match a {
            Action::Dictate => {
                if let Some(s) = &self.active {
                    if s.mode == Mode::Dictate {
                        s.finish.cancel();
                    }
                } else {
                    self.begin(Mode::Dictate);
                }
            }
            Action::Conversation => {
                if self.active.as_ref().is_some_and(|s| s.mode == Mode::Auto) {
                    self.active = None;
                } else {
                    self.begin(Mode::Auto);
                }
            }
            Action::Stop => {
                self.active = None;
                self.cap = None;
            }
            Action::Toggle => {
                if let Some(d) = &self.background.desktop {
                    if d.visible() && (d.tray || cfg!(target_os = "linux")) {
                        d.hide();
                    } else {
                        d.show();
                    }
                }
            }
            Action::Replay if !self.translated.is_empty() => self.begin(Mode::Replay),
            Action::Speak | Action::Translate
                if !self.text.trim().is_empty() && self.text.encode_utf16().count() <= 1000 =>
            {
                self.begin(if a == Action::Speak {
                    Mode::Speak
                } else {
                    Mode::Translate
                });
            }
            _ => {}
        }
    }
    pub(super) fn handle_desktop(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.focused);
        let events: Vec<_> = self
            .background
            .desktop
            .iter()
            .flat_map(|d| d.events.try_iter())
            .collect();
        for event in events {
            match event {
                Event::Hotkey(id) => {
                    if let Some(k) = self
                        .background
                        .prefs
                        .keys
                        .into_iter()
                        .flatten()
                        .find(|k| k.id() == id)
                        && self
                            .background
                            .desktop
                            .as_ref()
                            .is_some_and(|d| d.registered(k))
                        && let Some(action) = self.background.key(k, focused)
                    {
                        self.shortcut(action);
                    }
                }
                Event::Open | Event::Settings => {
                    if let Some(d) = &self.background.desktop {
                        d.show();
                    }
                    if matches!(event, Event::Settings) {
                        self.background.open();
                    }
                }
                Event::Stop => self.shortcut(Action::Stop),
                #[cfg(target_os = "linux")]
                Event::Quit => {
                    self.background.prefs.background = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                #[cfg(windows)]
                Event::Hidden => self.background.cancel(),
                #[cfg(windows)]
                Event::Explorer => {
                    if let Some(d) = &mut self.background.desktop {
                        d.update(self.lang, "Aspa", true);
                        if !d.tray {
                            d.show();
                        }
                    }
                }
            }
        }
        if !focused {
            return;
        }
        if self.background.editing()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            if self.background.capture.take().is_none() {
                self.background.cancel();
            }
            return;
        }
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = e
                {
                    Some((*key, *modifiers))
                } else {
                    None
                }
            })
        });
        if let Some((key, mods)) = pressed {
            let binding = Shortcut::from_key(key, mods);
            if self.background.capture.is_some()
                || binding.is_some_and(|k| self.background.prefs.keys.contains(&Some(k)))
            {
                ctx.input_mut(|i| {
                    i.consume_key(mods, key);
                    i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
                });
                if let Some(k) = binding {
                    if !self
                        .background
                        .desktop
                        .as_ref()
                        .is_some_and(|d| d.registered(k))
                        && let Some(action) = self.background.key(k, true)
                    {
                        self.shortcut(action);
                    }
                } else if self.background.capture.is_some() {
                    self.background.error = [
                        "Use F1 a F11 ou segure Ctrl ou Alt e aperte uma letra ou um número.",
                        "Use Ctrl or Alt with letters and numbers.",
                        "Используйте Ctrl или Alt с буквами и цифрами.",
                    ][self.lang]
                        .into();
                }
            }
        }
    }
    pub(super) fn background_ui(&mut self, ctx: &Context) {
        let l = self.lang;
        if let Some(d) = &mut self.background.desktop {
            let mut status = String::from("Aspa");
            if self
                .active
                .as_ref()
                .is_some_and(|s| matches!(s.mode, Mode::Dictate | Mode::Auto))
            {
                status.push_str(
                    [
                        " · Microfone ativo",
                        " · Microphone active",
                        " · Микрофон включён",
                    ][l],
                );
            }
            if self.cap.is_some() {
                status.push_str(
                    [
                        " · Legendas ativas",
                        " · Captions active",
                        " · Субтитры включены",
                    ][l],
                );
            }
            if let Some(issue) = self.error.or(self.cap_error) {
                status.push_str(" · ");
                status.push_str(issue.message(l));
            }
            d.update(l, &status, false);
            #[cfg(windows)]
            {
                d.poll_hidden(self.active.is_some() || self.cap.is_some());
                if !d.tray && !d.visible() {
                    d.show();
                }
            }
        }
        self.background.settings(ctx, l);
        if let Some(d) = &self.background.desktop {
            d.configure(&self.background.prefs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Modifiers;
    #[test]
    fn capturing_an_existing_binding_never_fires_it() {
        let mut bg = Background::default();
        let key = Shortcut::from_key(Key::F8, Modifiers::NONE).unwrap();
        bg.open();
        bg.capture = Some(Action::Translate);
        assert_eq!(bg.key(key, true), None);
        assert_eq!(bg.draft.as_ref().unwrap().duplicate(), Some(key));
        assert_eq!(bg.prefs.keys[Action::Translate as usize], None);
        bg.cancel();
        assert_eq!(bg.key(key, false), Some(Action::Dictate));
    }
    #[test]
    fn disabled_keys_do_not_trigger_actions() {
        let mut bg = Background::default();
        let key = Shortcut::from_key(Key::F9, Modifiers::NONE).unwrap();
        bg.prefs.keys[Action::Conversation as usize] = None;
        assert_eq!(bg.key(key, true), None);
    }
}
