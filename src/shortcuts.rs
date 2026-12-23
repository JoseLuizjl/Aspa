use anyhow::{Context, Result, ensure};
use eframe::egui::{Key, Modifiers};
use serde_json::{Value, json};
use std::{
    env, fmt, fs,
    path::{Path, PathBuf},
};
// Stable key IDs keep shortcut files compatible across desktops.
pub const MOD_ALT: u32 = 1;
pub const MOD_CONTROL: u32 = 2;
pub const MOD_SHIFT: u32 = 4;
pub const VK_F1: u16 = 0x70;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Dictate,
    Conversation,
    Stop,
    Toggle,
    Speak,
    Translate,
    Replay,
}
pub const ACTIONS: [Action; 7] = [
    Action::Dictate,
    Action::Conversation,
    Action::Stop,
    Action::Toggle,
    Action::Speak,
    Action::Translate,
    Action::Replay,
];
impl Action {
    pub fn title(self, l: usize) -> &'static str {
        (match self {
            Self::Dictate => ["Ditar", "Dictate", "Диктовка"],
            Self::Conversation => ["Conversa", "Hands-free", "Разговор"],
            Self::Stop => ["Parar tudo", "Stop all", "Остановить всё"],
            Self::Toggle => ["Mostrar ou ocultar", "Show or hide", "Показать или скрыть"],
            Self::Speak => ["Falar", "Speak", "Озвучить"],
            Self::Translate => ["Traduzir", "Translate", "Перевести"],
            Self::Replay => ["Repetir", "Replay", "Повтор"],
        })[l]
    }
    fn name(self) -> &'static str {
        [
            "dictate",
            "conversation",
            "stop",
            "toggle",
            "speak",
            "translate",
            "replay",
        ][self as usize]
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub mods: u32,
    pub vk: u32,
}
impl Shortcut {
    pub fn id(self) -> i32 {
        ((self.mods << 8) | self.vk) as i32
    }
    pub fn from_key(key: Key, m: Modifiers) -> Option<Self> {
        if m.mac_cmd {
            return None;
        }
        let mods = if m.ctrl { MOD_CONTROL } else { 0 }
            | if m.shift { MOD_SHIFT } else { 0 }
            | if m.alt { MOD_ALT } else { 0 };
        Self::new(key.name(), mods)
    }
    fn new(name: &str, mods: u32) -> Option<Self> {
        let vk = if let Some(s) = name.strip_prefix('F').filter(|s| !s.is_empty()) {
            let n = s.parse::<u32>().ok()?;
            // Windows reserves F12 for debuggers.
            if !(1..=24).contains(&n) || n == 12 {
                return None;
            }
            VK_F1 as u32 + n - 1
        } else {
            if mods & (MOD_CONTROL | MOD_ALT) == 0 {
                return None;
            }
            match name.as_bytes() {
                [c] if c.is_ascii_uppercase() || c.is_ascii_digit() => *c as u32,
                b"Space" => 32,
                _ => return None,
            }
        };
        Some(Self { mods, vk })
    }
    fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split('+');
        let key = parts.next_back()?;
        let mut mods = 0;
        for name in parts {
            let bit = match name {
                "Ctrl" => MOD_CONTROL,
                "Alt" => MOD_ALT,
                "Shift" => MOD_SHIFT,
                _ => return None,
            };
            if mods & bit != 0 {
                return None;
            }
            mods |= bit;
        }
        Self::new(key, mods)
    }
}
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (bit, label) in [
            (MOD_CONTROL, "Ctrl+"),
            (MOD_ALT, "Alt+"),
            (MOD_SHIFT, "Shift+"),
        ] {
            if self.mods & bit != 0 {
                f.write_str(label)?;
            }
        }
        match self.vk {
            32 => f.write_str("Space"),
            n if n >= VK_F1 as u32 => write!(f, "F{}", n - VK_F1 as u32 + 1),
            n => write!(f, "{}", n as u8 as char),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub background: bool,
    pub global: bool,
    pub keys: [Option<Shortcut>; ACTIONS.len()],
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            background: true,
            global: true,
            #[cfg(windows)]
            keys: ["F8", "F9", "Ctrl+Alt+F10", "Ctrl+Alt+F9", "", "", ""].map(Shortcut::parse),
            // Ctrl+Alt+Fn switches virtual terminals on Linux.
            #[cfg(target_os = "linux")]
            keys: ["F8", "F9", "Ctrl+Shift+F10", "Ctrl+Shift+F9", "", "", ""].map(Shortcut::parse),
        }
    }
}
impl Preferences {
    pub fn path() -> Result<PathBuf> {
        #[cfg(target_os = "linux")]
        {
            let config = env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
                .context("Missing config directory")?;
            Ok(config.join("aspa").join("shortcuts.json"))
        }
        #[cfg(windows)]
        Ok(
            PathBuf::from(env::var_os("APPDATA").context("APPDATA unavailable")?)
                .join("Aspa")
                .join("shortcuts.json"),
        )
    }
    pub fn duplicate(&self) -> Option<Shortcut> {
        self.keys
            .iter()
            .enumerate()
            .find_map(|(i, k)| k.filter(|key| self.keys[..i].contains(&Some(*key))))
    }
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let data: Value = serde_json::from_slice(&bytes)?;
        let mut prefs = Self {
            global: data["global"].as_bool().context("Invalid global setting")?,
            background: data["background"]
                .as_bool()
                .context("Invalid background setting")?,
            ..Self::default()
        };
        for a in ACTIONS {
            let key = data["keys"].get(a.name()).context("Missing shortcut")?;
            prefs.keys[a as usize] = if key.is_null() {
                None
            } else {
                Some(
                    Shortcut::parse(key.as_str().context("Invalid shortcut")?)
                        .context("Unsupported shortcut")?,
                )
            };
        }
        ensure!(prefs.duplicate().is_none(), "Duplicate shortcut");
        Ok(prefs)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        ensure!(self.duplicate().is_none(), "Duplicate shortcut");
        let mut data = json!({"background":self.background,"global":self.global,"keys":{}});
        for a in ACTIONS {
            data["keys"][a.name()] = json!(self.keys[a as usize].map(|k| k.to_string()));
        }
        fs::create_dir_all(path.parent().context("Invalid settings path")?)?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_vec_pretty(&data)?)?;
        fs::rename(temp, path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_validation() {
        for s in [
            "F12",
            "F0",
            "F25",
            "Shift+K",
            "Ctrl+Ctrl+J",
            "Ctrl+Escape",
            "A",
            "9",
            "",
        ] {
            assert!(Shortcut::parse(s).is_none());
        }
        for s in [
            "Ctrl+F",
            "F8",
            "F9",
            "Ctrl+Alt+F10",
            "Alt+Shift+9",
            "Ctrl+Space",
            "Ctrl+Shift+B",
        ] {
            assert_eq!(Shortcut::parse(s).unwrap().to_string(), s);
        }
        assert_eq!(
            Shortcut::from_key(Key::F8, Modifiers::NONE),
            Shortcut::parse("F8")
        );
        assert_eq!(
            Shortcut::from_key(Key::Num3, Modifiers::CTRL),
            Shortcut::parse("Ctrl+3")
        );
    }
    #[test]
    fn settings_round_trip() -> Result<()> {
        let path = std::env::temp_dir().join(format!("aspa-keys-test-{}.json", std::process::id()));
        let mut settings = Preferences::default();
        settings.save(&path)?;
        settings.keys[0] = None;
        settings.keys[5] = Shortcut::parse("Ctrl+Shift+T");
        settings.background = false;
        settings.save(&path)?;
        assert_eq!(Preferences::load(&path)?, settings);
        settings.keys[0] = settings.keys[5];
        assert!(settings.save(&path).is_err());
        assert_ne!(Preferences::load(&path)?, settings);
        fs::remove_file(path)?;
        Ok(())
    }
}
