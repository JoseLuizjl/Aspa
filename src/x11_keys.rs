use crate::shortcuts::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, Shortcut, VK_F1};
use anyhow::{Context, Result};
use crossbeam_channel::Sender;
use eframe::egui;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    thread,
};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xproto::{ConnectionExt, GrabMode, ModMask, Window},
    },
    rust_connection::RustConnection,
};

use super::Event as AppEvent;

type Chord = (u8, u16);
const LOCKS: [u16; 4] = [0, 2, 16, 18]; // Caps Lock, Num Lock and both.

pub struct Keys {
    conn: Arc<RustConnection>,
    root: Window,
    codes: HashMap<u32, u8>,
    bindings: Arc<Mutex<HashMap<Chord, Shortcut>>>,
}

impl Keys {
    pub fn connect(tx: Sender<AppEvent>, ctx: egui::Context) -> Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let setup = conn.setup();
        let root = setup.roots[screen].root;
        let first = setup.min_keycode;
        let mapping = conn
            .get_keyboard_mapping(first, setup.max_keycode - first + 1)?
            .reply()?;
        let mut codes = HashMap::new();
        for (i, syms) in mapping
            .keysyms
            .chunks(mapping.keysyms_per_keycode as usize)
            .enumerate()
        {
            for &sym in syms {
                codes.entry(sym).or_insert(first + i as u8);
            }
        }
        let conn = Arc::new(conn);
        let bindings = Arc::new(Mutex::new(HashMap::<Chord, Shortcut>::new()));
        let events = conn.clone();
        let active = bindings.clone();
        thread::spawn(move || {
            let mut released = None;
            while let Ok(event) = events.wait_for_event() {
                match event {
                    Event::KeyRelease(e) => released = Some((e.detail, e.time)),
                    Event::KeyPress(e) => {
                        if released.take() == Some((e.detail, e.time)) {
                            continue;
                        }
                        let mods = u16::from(e.state) & !18;
                        let shortcut = active.lock().unwrap().get(&(e.detail, mods)).copied();
                        if let Some(k) = shortcut {
                            if tx.send(AppEvent::Hotkey(k.id())).is_err() {
                                break;
                            }
                            ctx.request_repaint();
                        }
                    }
                    _ => {}
                }
            }
        });
        Ok(Self {
            conn,
            root,
            codes,
            bindings,
        })
    }

    fn chord(&self, k: Shortcut) -> Result<Chord> {
        let symbol = if k.vk >= u32::from(VK_F1) {
            anyhow::ensure!(
                k.mods & (MOD_CONTROL | MOD_ALT) != (MOD_CONTROL | MOD_ALT),
                "Reserved for virtual terminals"
            );
            0xffbe + k.vk - u32::from(VK_F1)
        } else {
            k.vk
        };
        let mut mask = 0;
        for (key, bit) in [(MOD_CONTROL, 4), (MOD_ALT, 8), (MOD_SHIFT, 1)] {
            if k.mods & key != 0 {
                mask |= bit;
            }
        }
        Ok((
            *self
                .codes
                .get(&symbol)
                .context("Key is unavailable on this layout")?,
            mask,
        ))
    }

    pub fn registered(&self, k: Shortcut) -> bool {
        self.bindings.lock().unwrap().values().any(|v| *v == k)
    }

    pub fn grab(&self, k: Shortcut) -> Result<()> {
        if self.registered(k) {
            return Ok(());
        }
        let (code, mask) = self.chord(k)?;
        let mut bindings = self.bindings.lock().unwrap();
        for (i, lock) in LOCKS.iter().enumerate() {
            let result = self
                .conn
                .grab_key(
                    false,
                    self.root,
                    ModMask::from(mask | lock),
                    code,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )?
                .check();
            if let Err(e) = result {
                self.release((code, mask), &LOCKS[..i]);
                return Err(e.into());
            }
        }
        bindings.insert((code, mask), k);
        Ok(())
    }

    fn release(&self, (code, mask): Chord, locks: &[u16]) {
        for lock in locks {
            let _ = self
                .conn
                .ungrab_key(code, self.root, ModMask::from(mask | lock));
        }
        let _ = self.conn.flush();
    }

    pub fn retain(&self, wanted: &[Shortcut]) {
        self.bindings.lock().unwrap().retain(|&chord, k| {
            if wanted.contains(k) {
                return true;
            }
            self.release(chord, &LOCKS);
            false
        });
    }

    pub fn current(&self) -> Vec<Shortcut> {
        self.bindings.lock().unwrap().values().copied().collect()
    }
}
impl Drop for Keys {
    fn drop(&mut self) {
        self.retain(&[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an isolated Xvfb display and xdotool"]
    fn x11_hotkey() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let keys = Keys::connect(tx, egui::Context::default()).unwrap();
        let prefs = crate::shortcuts::Preferences::default();
        let shortcut = prefs.keys[crate::shortcuts::Action::Stop as usize].unwrap();
        assert!(
            keys.chord(Shortcut {
                mods: MOD_CONTROL | MOD_ALT,
                ..shortcut
            })
            .is_err()
        );
        keys.grab(shortcut).unwrap();
        assert!(
            std::process::Command::new("xdotool")
                .args(["key", "ctrl+shift+F10"])
                .status()
                .unwrap()
                .success()
        );
        assert!(matches!(
            rx.recv_timeout(std::time::Duration::from_secs(3)),
            Ok(AppEvent::Hotkey(id)) if id == shortcut.id()
        ));
        keys.retain(&[]);
        assert!(!keys.registered(shortcut));
    }
}
