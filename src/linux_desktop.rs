use crate::shortcuts::{Preferences, Shortcut};
use anyhow::Result;
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::{Context, ViewportCommand};
use ksni::blocking::TrayMethods;
use std::env;

#[path = "x11_keys.rs"]
mod x11_keys;
use x11_keys::Keys;

fn language_index(locale: &str) -> usize {
    let primary = locale.split(['-', '_', '.', '@']).next().unwrap_or("");
    if primary.eq_ignore_ascii_case("pt") {
        0
    } else if primary.eq_ignore_ascii_case("ru") {
        2
    } else {
        1
    }
}

pub fn ui_language() -> usize {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|k| env::var(k).ok())
        .find(|s| !s.is_empty())
        .map_or(1, |s| language_index(&s))
}

#[derive(Clone, Copy)]
pub enum Event {
    Hotkey(i32),
    Open,
    Settings,
    Stop,
    Quit,
}

struct Tray {
    tx: Sender<Event>,
    ctx: Context,
    locale: usize,
    status: String,
}
impl Tray {
    fn send(&self, event: Event) {
        if self.tx.send(event).is_ok() {
            self.ctx.request_repaint();
        }
    }
}
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "aspa".into()
    }
    fn title(&self) -> String {
        self.status.clone()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.status.clone(),
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Event::Open);
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        static ICON: std::sync::LazyLock<ksni::Icon> = std::sync::LazyLock::new(|| {
            let mut data = image::load_from_memory_with_format(
                include_bytes!("../assets/Aspa.ico"),
                image::ImageFormat::Ico,
            )
            .expect("Invalid embedded icon")
            .thumbnail(48, 48)
            .into_rgba8()
            .into_raw();
            for pixel in data.as_chunks_mut::<4>().0 {
                pixel.rotate_right(1);
            }
            ksni::Icon {
                width: 48,
                height: 48,
                data,
            }
        });
        vec![ICON.clone()]
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        [
            (Event::Open, ["Abrir Aspa", "Open Aspa", "Открыть Aspa"]),
            (Event::Settings, ["Atalhos", "Shortcuts", "Клавиши"]),
            (Event::Stop, ["Parar tudo", "Stop all", "Остановить всё"]),
            (Event::Quit, ["Sair", "Quit", "Выход"]),
        ]
        .into_iter()
        .map(|(event, names)| {
            ksni::menu::StandardItem {
                label: names[self.locale].into(),
                activate: Box::new(move |tray: &mut Self| tray.send(event)),
                ..Default::default()
            }
            .into()
        })
        .collect()
    }
}

pub struct Desktop {
    ctx: Context,
    pub events: Receiver<Event>,
    pub tray: bool,
    handle: Option<ksni::blocking::Handle<Tray>>,
    keys: Option<Keys>,
    status: String,
    locale: usize,
}
impl Desktop {
    pub fn attach(cc: &eframe::CreationContext<'_>, locale: usize) -> Result<Self> {
        let ctx = cc.egui_ctx.clone();
        let (tx, events) = crossbeam_channel::unbounded();
        let keys = if env::var_os("WAYLAND_DISPLAY").is_some()
            || env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland")
        {
            None
        } else {
            Keys::connect(tx.clone(), ctx.clone()).ok()
        };
        let status = String::from("Aspa");
        let handle = Tray {
            ctx: ctx.clone(),
            tx,
            locale,
            status: status.clone(),
        }
        .spawn()
        .ok();
        Ok(Self {
            ctx,
            events,
            tray: handle.is_some(),
            handle,
            keys,
            status,
            locale,
        })
    }
    pub fn global_available(&self) -> bool {
        self.keys.is_some()
    }
    pub fn registered(&self, k: Shortcut) -> bool {
        self.keys.as_ref().is_some_and(|keys| keys.registered(k))
    }
    pub fn start_keys(&mut self, prefs: &Preferences) -> Vec<String> {
        let Some(keys) = &self.keys else {
            return vec![];
        };
        prefs
            .keys
            .iter()
            .flatten()
            .filter(|&&k| prefs.global && keys.grab(k).is_err())
            .map(ToString::to_string)
            .collect()
    }
    pub fn apply(&mut self, prefs: &Preferences, save: impl FnOnce() -> Result<()>) -> Result<()> {
        let Some(keys) = &self.keys else {
            return save();
        };
        let old = keys.current();
        let requested: Vec<_> = prefs
            .keys
            .iter()
            .flatten()
            .copied()
            .filter(|_| prefs.global)
            .collect();
        for &key in &requested {
            if keys.grab(key).is_err() {
                keys.retain(&old);
                anyhow::bail!(key);
            }
        }
        if let Err(e) = save() {
            keys.retain(&old);
            return Err(e);
        }
        keys.retain(&requested);
        Ok(())
    }
    pub fn update(&mut self, locale: usize, status: &str, _recreate: bool) {
        if let Some(handle) = &self.handle {
            self.tray = !handle.is_closed();
            if self.tray && (self.locale != locale || self.status != status) {
                self.tray = handle
                    .update(|tray| {
                        tray.locale = locale;
                        status.clone_into(&mut tray.status);
                    })
                    .is_some();
                self.locale = locale;
                status.clone_into(&mut self.status);
            }
        }
    }
    pub fn visible(&self) -> bool {
        !self.ctx.input(|i| i.viewport().minimized.unwrap_or(false))
    }
    pub fn hide(&self) {
        self.ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    pub fn show(&self) {
        self.ctx
            .send_viewport_cmd(ViewportCommand::Minimized(false));
        self.ctx.send_viewport_cmd(ViewportCommand::Focus);
    }
    pub fn configure(&self, prefs: &Preferences) {
        if self.tray && prefs.background && self.ctx.input(|i| i.viewport().close_requested()) {
            self.ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linux_display_languages() {
        for (s, l) in [
            ("pt_BR.UTF-8", 0),
            ("pt-PT", 0),
            ("ru_RU", 2),
            ("ru", 2),
            ("en_US", 1),
            ("C.UTF-8", 1),
            ("de_DE", 1),
            ("", 1),
        ] {
            assert_eq!(language_index(s), l);
        }
    }
}
