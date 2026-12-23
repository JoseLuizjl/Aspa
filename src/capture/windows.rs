use super::Source;
use crate::{
    issue::Issue,
    stt::{self, Worker},
};
use anyhow::{Context, Result, ensure};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::{Diagnostics::ToolHelp::*, RemoteDesktop::ProcessIdToSessionId},
};

impl Source {
    fn executables(self) -> &'static [&'static str] {
        match self {
            Self::Discord => &["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe"],
            Self::Teams => &["ms-teams.exe", "Teams.exe"],
            Self::Slack => &["slack.exe"],
            Self::Chrome => &["chrome.exe"],
            Self::Edge => &["msedge.exe"],
            Self::Firefox => &["firefox.exe"],
            Self::Brave => &["brave.exe"],
            Self::Opera => &["opera.exe"],
            Self::System => &[],
        }
    }

    pub fn start(self) -> Result<Worker> {
        let id = std::process::id();
        let target = if self == Self::System {
            ("--capture-others", id)
        } else {
            let session = session_of(id).context(Issue::CaptureLost)?;
            let processes = running_apps(self, session)?;
            ("--capture", self.root(&processes)?)
        };
        stt::audio(&[target.0, &target.1.to_string()])
    }

    // Chromium-based apps usually play sound in a subprocess. Capture the
    // entire tree, never widen the scope when the app closes or has two roots.
    fn root(self, processes: &[(u32, u32)]) -> Result<u32> {
        let mut roots = processes
            .iter()
            .filter(|(_, parent)| !processes.iter().any(|(id, _)| id == parent));
        let root = roots.next().context(if self == Self::Discord {
            Issue::DiscordClosed
        } else {
            Issue::AppClosed
        })?;
        ensure!(roots.next().is_none(), Issue::MultipleApps);
        Ok(root.0)
    }
}

fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0;
    (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
}

fn running_apps(source: Source, session: u32) -> Result<Vec<(u32, u32)>> {
    let mut matches = vec![];
    // Only executable names and process IDs from this Windows session are needed.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        ensure!(snapshot != INVALID_HANDLE_VALUE, Issue::CaptureLost);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snapshot, &mut entry);
        while ok != 0 {
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
            if source
                .executables()
                .iter()
                .any(|exe| name.eq_ignore_ascii_case(exe))
                && session_of(entry.th32ProcessID) == Some(session)
            {
                matches.push((entry.th32ProcessID, entry.th32ParentProcessID));
            }
            ok = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::SOURCES;
    #[test]
    fn only_the_requested_tree_is_selected() {
        for source in SOURCES {
            if source == Source::System {
                continue;
            }
            assert_eq!(source.root(&[(71, 70), (72, 71), (70, 1)]).unwrap(), 70);
            assert!(source.root(&[]).is_err());
            assert_eq!(
                Issue::from_error(&source.root(&[(10, 1), (11, 1)]).unwrap_err()),
                Issue::MultipleApps
            );
        }
    }
    #[test]
    fn browser_sources_are_distinct() {
        for (source, exe) in [
            (Source::Brave, "brave.exe"),
            (Source::Opera, "opera.exe"),
            (Source::Chrome, "chrome.exe"),
        ] {
            assert!(source.is_browser());
            let owners: Vec<_> = SOURCES
                .into_iter()
                .filter(|s| s.executables().contains(&exe))
                .collect();
            assert_eq!(owners, [source]);
        }
    }
    #[test]
    fn session_snapshot_is_available() {
        let session = session_of(std::process::id()).unwrap();
        assert!(running_apps(Source::Discord, session).is_ok());
    }
}
