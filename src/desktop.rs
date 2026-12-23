use crate::shortcuts::{Preferences, Shortcut};
use anyhow::{Context, Result, ensure};
use crossbeam_channel::{Receiver, Sender};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::RefCell, ptr::null};
use windows_sys::{
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultUILanguage,
        System::SystemServices::{LANG_PORTUGUESE, LANG_RUSSIAN},
        UI::{
            Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

pub fn ui_language() -> usize {
    language_index(unsafe { GetUserDefaultUILanguage() })
}

fn language_index(lang_id: u16) -> usize {
    // Windows stores the primary language in the low ten bits of a LANGID.
    match u32::from(lang_id) & 0x03ff {
        LANG_PORTUGUESE => 0,
        LANG_RUSSIAN => 2,
        _ => 1, // English also covers unknown or unsupported languages.
    }
}

const TRAY: u32 = WM_APP + 175;
const SUBCLASS: usize = 0x4153;
#[derive(Debug, Clone, Copy)]
pub enum Event {
    Hotkey(i32),
    Open,
    Settings,
    Stop,

    Explorer,
    Hidden,
}
struct Bridge {
    sender: Sender<Event>,
    hwnd: HWND,
    hide_on_close: bool,
    exiting: bool,
    restore_key: Option<i32>,
    taskbar: u32,
    locale: usize,
}
// Winit dispatches window messages on the same thread that owns the app.
// Do not hold a borrow during TrackPopupMenu: its nested loop can reenter us.
thread_local! {static BRIDGE:RefCell<Option<Bridge>>=const{RefCell::new(None)};}
fn signal(event: Event) {
    BRIDGE.with_borrow(|state| {
        if let Some(b) = state {
            let _ = b.sender.send(event);
            // A hidden window receives no ordinary paint invalidations.
            unsafe {
                PostMessageW(b.hwnd, WM_PAINT, 0, 0);
            }
        }
    });
}
fn menu(hwnd: HWND) {
    let l = BRIDGE.with_borrow(|s| s.as_ref().map_or(0, |b| b.locale));
    let items = [
        ["Abrir Aspa", "Open Aspa", "Открыть Aspa"],
        [
            "Atalhos e segundo plano",
            "Shortcuts and background",
            "Клавиши и фоновый режим",
        ],
        ["Parar tudo", "Stop all", "Остановить всё"],
        ["Sair", "Quit", "Выход"],
    ];
    // The menu owns copies of the labels and is destroyed after selection.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            signal(Event::Open);
            return;
        }
        for (i, label) in items.iter().enumerate() {
            if i == 3 {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            let title: Vec<_> = label[l].encode_utf16().chain([0]).collect();
            AppendMenuW(menu, MF_STRING, i + 1, title.as_ptr());
        }
        let mut pos = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pos);
        SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        match choice {
            1 => restore(hwnd),
            2 => {
                restore(hwnd);
                signal(Event::Settings)
            }
            3 => signal(Event::Stop),
            4 => exit_window(hwnd),
            _ => {}
        }
    }
}
fn restore(hwnd: HWND) {
    unsafe {
        ShowWindow(
            hwnd,
            if IsIconic(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        SetForegroundWindow(hwnd);
    }
    signal(Event::Open);
}
fn exit_window(hwnd: HWND) {
    BRIDGE.with_borrow_mut(|b| {
        if let Some(b) = b {
            b.hide_on_close = false;
            b.exiting = true;
        }
    });
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
}
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_TIMER && w == SUBCLASS {
        unsafe {
            PostMessageW(hwnd, WM_PAINT, 0, 0);
        }
        return 0;
    }
    if msg == WM_CLOSE && BRIDGE.with_borrow(|b| b.as_ref().is_some_and(|b| b.hide_on_close)) {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
        signal(Event::Hidden);
        return 0;
    }
    if msg == WM_HOTKEY {
        if BRIDGE.with_borrow(|b| b.as_ref().is_some_and(|b| b.restore_key == Some(w as i32)))
            && unsafe { IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 }
        {
            restore(hwnd);
            return 0;
        }
        signal(Event::Hotkey(w as i32));
        return 0;
    }
    if msg == TRAY && w == 1 {
        match l as u32 {
            WM_LBUTTONUP => restore(hwnd),
            WM_RBUTTONUP => menu(hwnd),
            _ => {}
        }
        return 0;
    }
    if msg >= 0xc000 && BRIDGE.with_borrow(|b| b.as_ref().is_some_and(|s| s.taskbar == msg)) {
        signal(Event::Explorer);
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}
pub struct Desktop {
    hwnd: HWND,
    icon: HICON,
    pub tray: bool,
    pub events: Receiver<Event>,
    registered: Vec<Shortcut>,
    last_status: String,
    polling: bool,
}
impl Desktop {
    pub fn attach(cc: &eframe::CreationContext<'_>, locale: usize) -> Result<Self> {
        let RawWindowHandle::Win32(handle) = cc.window_handle()?.as_raw() else {
            anyhow::bail!("Missing Windows handle")
        };
        let hwnd = handle.hwnd.get() as HWND;
        let (sender, events) = crossbeam_channel::unbounded();
        // The subclass has no pointer to App and is detached on the UI thread.
        unsafe {
            // LoadIconW shares the executable's icon for the lifetime of the module.
            let module = GetWindowLongPtrW(hwnd, GWLP_HINSTANCE) as HINSTANCE;
            let icon = LoadIconW(module, std::ptr::without_provenance(1));
            ensure!(!icon.is_null(), "Missing Aspa tray icon");
            ensure!(
                SetWindowSubclass(hwnd, Some(callback), SUBCLASS, 0) != 0,
                "Windows integration unavailable"
            );
            let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
            BRIDGE.with_borrow_mut(|s| {
                *s = Some(Bridge {
                    sender,
                    hwnd,
                    hide_on_close: false,
                    exiting: false,
                    restore_key: None,
                    taskbar,
                    locale,
                })
            });
            let mut d = Self {
                hwnd,
                icon,
                tray: false,
                events,
                registered: vec![],
                last_status: String::new(),
                polling: false,
            };
            d.update(locale, "Aspa", true);
            Ok(d)
        }
    }
    fn icon_data(&self, tip: &str) -> NOTIFYICONDATAW {
        // Unused balloon and GUID fields must be zero for Shell_NotifyIcon.
        let mut info: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        info.hWnd = self.hwnd;
        info.uID = 1;
        info.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        info.uCallbackMessage = TRAY;
        info.hIcon = self.icon;
        for (slot, ch) in info.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
            *slot = ch;
        }
        info
    }
    pub fn update(&mut self, l: usize, tip: &str, recreate: bool) {
        BRIDGE.with_borrow_mut(|s| {
            if let Some(b) = s {
                b.locale = l;
            }
        });
        if !recreate && self.last_status == tip {
            return;
        }
        let info = self.icon_data(tip);
        let op = if self.tray && !recreate {
            NIM_MODIFY
        } else {
            NIM_ADD
        };
        self.tray = unsafe {
            Shell_NotifyIconW(op, &info) != 0 || Shell_NotifyIconW(NIM_MODIFY, &info) != 0
        };
        self.last_status = tip.into();
    }
    pub fn configure(&self, prefs: &Preferences) {
        BRIDGE.with_borrow_mut(|b| {
            if let Some(b) = b {
                b.hide_on_close = !b.exiting && self.tray && prefs.background;
                b.restore_key = prefs.keys[crate::shortcuts::Action::Toggle as usize]
                    .filter(|k| self.registered(*k))
                    .map(Shortcut::id);
            }
        });
    }
    pub fn registered(&self, k: Shortcut) -> bool {
        self.registered.contains(&k)
    }
    fn register(&mut self, k: Shortcut) -> bool {
        if self.registered(k) {
            return true;
        }
        if unsafe { RegisterHotKey(self.hwnd, k.id(), k.mods | MOD_NOREPEAT, k.vk) } == 0 {
            return false;
        }
        self.registered.push(k);
        true
    }
    pub fn start_keys(&mut self, prefs: &Preferences) -> Vec<String> {
        if !prefs.global {
            return vec![];
        }
        prefs
            .keys
            .iter()
            .flatten()
            .filter(|&&k| !self.register(k))
            .map(ToString::to_string)
            .collect()
    }
    fn retain(&mut self, keys: &[Shortcut]) {
        self.registered.retain(|k| {
            if keys.contains(k) {
                return true;
            }
            unsafe {
                UnregisterHotKey(self.hwnd, k.id());
            }
            false
        });
    }
    pub fn apply(&mut self, prefs: &Preferences, save: impl FnOnce() -> Result<()>) -> Result<()> {
        let old = self.registered.clone();
        let wanted: Vec<_> = prefs
            .keys
            .iter()
            .flatten()
            .copied()
            .filter(|_| prefs.global)
            .collect();
        // Keep the old bindings reserved until both registration and persistence succeed.
        for &k in &wanted {
            if !self.register(k) {
                self.retain(&old);
                anyhow::bail!(k);
            }
        }
        if let Err(e) = save() {
            self.retain(&old);
            return Err(e).context("shortcuts.json");
        }
        self.retain(&wanted);
        Ok(())
    }
    // The normal egui repaint timer relies on a visible surface. Keep
    // draining worker results only while a background job is active.
    pub fn poll_hidden(&mut self, active: bool) {
        let needed = active && !self.visible();
        if needed != self.polling {
            unsafe {
                if needed {
                    self.polling = SetTimer(self.hwnd, SUBCLASS, 200, None) != 0;
                } else {
                    KillTimer(self.hwnd, SUBCLASS);
                    self.polling = false;
                }
            }
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 }
    }
    pub fn show(&self) {
        unsafe {
            ShowWindow(
                self.hwnd,
                if IsIconic(self.hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(self.hwnd);
        }
    }
    pub fn hide(&self) {
        if self.tray {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        self.retain(&[]);
        if self.hwnd.is_null() {
            return;
        }
        self.poll_hidden(false);
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(callback), SUBCLASS);
            Shell_NotifyIconW(NIM_DELETE, &self.icon_data(""));
        }
        BRIDGE.with_borrow_mut(|s| *s = None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_SHIFT, VK_F22, VK_F23,
    };
    #[test]
    fn windows_display_languages_ignore_region() {
        for (id, language) in [
            (0x0416, "pt"),
            (0x0816, "pt"),
            (0x0409, "en"),
            (0x0809, "en"),
            (0x0419, "ru"),
            (0x0819, "ru"),
        ] {
            assert_eq!(aspa::language::LANG[language_index(id)], language);
        }
    }

    #[test]
    fn missing_and_unsupported_languages_use_english() {
        for id in [0, 0x040c, 0x0c0a, 0x0411, 0xffff] {
            assert_eq!(aspa::language::LANG[language_index(id)], "en");
        }
    }

    #[test]
    #[ignore = "temporarily registers two test combinations on the Windows desktop"]
    fn hotkey_conflict_preserves_previous_bindings() -> Result<()> {
        let mods = MOD_CONTROL | MOD_SHIFT | MOD_ALT;
        let old = Shortcut {
            mods,
            vk: VK_F22.into(),
        };
        let occupied = Shortcut {
            mods,
            vk: VK_F23.into(),
        };
        // Use thread registrations so the test never attaches to a running Aspa window.
        let mut keys = Vec::new();
        for k in [old, occupied] {
            ensure!(
                unsafe { RegisterHotKey(null_mut(), k.id(), mods, k.vk) } != 0,
                "Unavailable test key"
            );
            keys.push(k);
        }
        let (tx, events) = crossbeam_channel::unbounded();
        let mut desktop = Desktop {
            hwnd: null_mut(),
            icon: null_mut(),
            tray: false,
            events,
            registered: vec![old],
            polling: false,
            last_status: String::new(),
        };
        let mut prefs = Preferences {
            keys: [None; 7],
            ..Preferences::default()
        };
        prefs.keys[0] = Some(occupied);
        let error = desktop
            .apply(&prefs, || panic!("Conflict must prevent saving"))
            .unwrap_err();
        assert_eq!(error.downcast_ref::<Shortcut>(), Some(&occupied));
        assert_eq!(desktop.registered, [old]);
        assert_ne!(unsafe { UnregisterHotKey(null_mut(), occupied.id()) }, 0);
        assert!(
            desktop
                .apply(&prefs, || anyhow::bail!("read only"))
                .is_err()
        );
        assert_eq!(desktop.registered, [old]);
        desktop.apply(&prefs, || Ok(()))?;
        assert_eq!(desktop.registered, [occupied]);
        prefs.global = false;
        desktop.apply(&prefs, || Ok(()))?;
        assert!(desktop.registered.is_empty());
        for k in keys {
            assert_ne!(unsafe { RegisterHotKey(null_mut(), k.id(), mods, k.vk) }, 0);
            unsafe {
                UnregisterHotKey(null_mut(), k.id());
            }
        }
        drop(tx);
        Ok(())
    }
}
