use crate::App;
use anyhow::{Context, Result};
use aspa::{memory::Memory, pipeline::Services};
use eframe::egui::{RichText, Ui};
use std::{env, fs, path::PathBuf, sync::Arc};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Mode {
    #[default]
    Session,
    Remember,
    Paused,
}

#[derive(Default)]
pub(super) struct Settings {
    mode: Mode,
    confirm: bool,
    cleared: bool,
    failed: bool,
}

fn directory() -> Result<PathBuf> {
    #[cfg(windows)]
    let root = PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA unavailable")?)
        .join("Aspa");
    #[cfg(target_os = "linux")]
    let root = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
        .context("Missing data directory")?
        .join("aspa");
    Ok(root.join("memory"))
}

impl App {
    pub(super) fn load_memory(&mut self) {
        let load = || -> Result<Option<Services>> {
            let dir = directory()?;
            if dir.join("enabled").try_exists()? {
                return Ok(Some(Services::with_memory(Memory::open(&dir)?)?));
            }
            Ok(None)
        };
        match load() {
            Ok(Some(services)) => {
                self.services = Arc::new(services);
                self.storage.mode = Mode::Remember;
            }
            Ok(None) => {}
            Err(_) => {
                self.storage.mode = Mode::Paused;
                self.storage.failed = true;
            }
        }
    }

    fn change_memory(&mut self, mode: Mode, erase: bool) -> Result<()> {
        let dir = directory()?;
        self.set_memory(&dir, mode, erase)
    }

    fn set_memory(&mut self, dir: &std::path::Path, mode: Mode, erase: bool) -> Result<()> {
        let flag = dir.join("enabled");
        let private = Arc::new(Services::new()?);
        // Disconnect writers before removal, including a cancelled request still winding down.
        self.services.memory.close();
        self.services = private;
        self.storage.mode = if flag.try_exists()? {
            Mode::Paused
        } else {
            Mode::Session
        };
        if mode == Mode::Session && flag.try_exists()? {
            fs::remove_file(&flag)?;
            self.storage.mode = Mode::Session;
        }
        if erase {
            Memory::erase(dir)?;
        }
        if mode == Mode::Remember {
            let services = Services::with_memory(Memory::open(dir)?)?;
            if !flag.try_exists()? {
                fs::write(&flag, b"1")?;
            }
            self.services = Arc::new(services);
        }
        self.storage.mode = mode;
        Ok(())
    }

    pub(super) fn memory_controls(&mut self, ui: &mut Ui) {
        let colors = crate::theme::colors(ui);
        let lang = self.lang;
        let tr = |v: [&'static str; 3]| v[lang];
        let mode = self.storage.mode;
        let hits = self.services.memory.hits();
        let title = tr(["Memória local", "Local memory", "Локальная память"]);
        let status = match mode {
            Mode::Session => tr(["Só nesta sessão", "Session only", "До закрытия"]),
            Mode::Paused => tr(["Pausada", "Paused", "Приостановлена"]),
            Mode::Remember => tr(["Ativa", "On", "Включена"]),
        };
        let mut change = None;
        eframe::egui::CollapsingHeader::new(RichText::new(format!("{title} · {status}")).color(colors.teal).strong()).id_salt("memory").show(ui,|ui|{
            ui.label(tr([
                "Salve neste computador suas frases, traduções e o áudio gerado pelo Aspa. A memória não inclui legendas nem gravações do microfone.",
                "Save your phrases, translations and generated audio on this computer. Aspa leaves out captions and microphone recordings.",
                "Сохраняйте свои фразы, переводы и озвучку на компьютере. Aspa не сохраняет субтитры и записи микрофона.",
            ]));
            ui.label(tr([
                "Os arquivos ocupam até 70 MiB e não têm criptografia. Desativar a memória não apaga os dados.",
                "Files use up to 70 MiB and are unencrypted. Turning memory off keeps the files.",
                "Файлы занимают до 70 МиБ и не шифруются. При отключении памяти они остаются на диске.",
            ]));
            ui.label(format!("{} {hits}",tr(["Reutilizações nesta sessão","Reuses this session","Повторных использований за сеанс"])));
            let busy=self.active.is_some();
            if busy {
                ui.label(tr(["Pare a fala ou o ditado antes de alterar a memória.","Finish speaking or dictating before changing memory.","Сначала завершите озвучку или диктовку."]));
            }
            ui.add_enabled_ui(!busy,|ui|{
                let mut enabled=mode!=Mode::Session;
                if ui.checkbox(&mut enabled,tr(["Lembrar ao fechar o Aspa","Remember after closing Aspa","Сохранять между запусками"])).changed() {
                    change=Some((if enabled {Mode::Remember}else{Mode::Session},false));
                }
                if mode!=Mode::Session {
                    let mut paused=mode==Mode::Paused;
                    if ui.checkbox(&mut paused,tr(["Pausar até reabrir o Aspa","Pause until next launch","Пауза до следующего запуска"])).changed(){
                        change=Some((if paused {Mode::Paused} else {Mode::Remember},false));
                    }
                }
                if self.storage.confirm {
                    ui.label(tr(["Apagar todas as frases, traduções e vozes salvas?","Delete all saved phrases, translations and audio?","Удалить все сохранённые фразы, переводы и озвучку?"]));
                    ui.horizontal_wrapped(|ui|{
                        if ui.button(RichText::new(tr(["Apagar","Delete","Удалить"])).color(colors.red)).clicked(){ change=Some((mode,true)); }
                        if ui.button(tr(["Cancelar","Cancel","Отмена"])).clicked(){self.storage.confirm=false;}
                    });
                } else if ui.button(tr(["Limpar memória","Clear memory","Очистить память"])).clicked(){
                    self.storage.confirm=true;
                    self.storage.cleared=false;
                }
                if self.storage.cleared {
                    ui.colored_label(colors.teal,tr(["Memória apagada.","Memory cleared.","Память очищена."]));
                }
            });
        });
        if let Some((mode, erase)) = change {
            let failed = self.change_memory(mode, erase).is_err();
            self.storage.failed = failed;
            self.storage.cleared = erase && !failed;
            self.storage.confirm = false;
        }
        if self.storage.failed || self.services.memory.failed() {
            ui.colored_label(colors.red,tr([
                "Não foi possível salvar as alterações. Confira o espaço em disco e a permissão de escrita na pasta de dados.",
                "Aspa couldn’t update local memory. Check free space and write access to the data folder.",
                "Не удалось обновить локальную память. Проверьте место на диске и права на запись в папку данных.",
            ]));
        }
        ui.separator();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_clear_and_disable_are_distinct() {
        let dir = std::env::temp_dir().join(format!("aspa-controls-{}", std::process::id()));
        let flag = dir.join("enabled");
        let mut app = App::new(&eframe::egui::Context::default()).unwrap();
        assert!(!app.services.memory.enabled());
        app.set_memory(&dir, Mode::Remember, false).unwrap();
        assert!(app.services.memory.enabled() && flag.is_file());
        app.set_memory(&dir, Mode::Paused, false).unwrap();
        assert!(!app.services.memory.enabled() && flag.is_file());
        app.set_memory(&dir, Mode::Session, false).unwrap();
        assert!(!flag.exists() && dir.join("voices-v1.sqlite3").is_file());
        app.set_memory(&dir, Mode::Session, true).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir(dir).unwrap();
    }
}
