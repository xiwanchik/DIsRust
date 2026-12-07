//! Optional Windows recovery UI. No automatic elevation, downloads or engine
//! execution on a healthy connection. The reviewed companion is separate.
use crate::app::{ConnState, RustCord, Screen};
use eframe::egui;
use std::os::windows::{ffi::{OsStrExt, OsStringExt}, fs::MetadataExt};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::UI::Shell::{SHGetFolderPathW, ShellExecuteW, CSIDL_PROGRAM_FILES, CSIDL_SYSTEM};

const DELAY: Duration = Duration::from_secs(12);
const INSTRUCTIONS: &str = "https://github.com/xiwanchik/DIsRust/blob/feature/discord-network-recovery/security/network-recovery/README.md";
const HELPER: &[u8] = include_bytes!("../../../security/network-recovery/Start-DiscordRecovery.ps1");

fn known_folder(id: i32) -> Result<PathBuf, String> {
    let mut buffer = [0u16; 260];
    let hr = unsafe { SHGetFolderPathW(std::ptr::null_mut(), id, std::ptr::null_mut(), 0, buffer.as_mut_ptr()) };
    if hr < 0 { return Err("Windows system folder is unavailable".into()); }
    let len = buffer.iter().position(|&u| u == 0).unwrap_or(buffer.len());
    if len == 0 { return Err("Windows system folder is empty".into()); }
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len])))
}

fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}

fn ordinary_path(path: &Path) -> bool {
    // Refuse a junction/symlink for the optional installation and script.
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & 0x400 == 0)
}

fn launch() -> Result<(), String> {
    let dir = known_folder(CSIDL_PROGRAM_FILES as i32)?.join("DIsRust Network Recovery");
    let script = dir.join("Start-DiscordRecovery.ps1");
    if !ordinary_path(&dir) || !ordinary_path(&script) {
        return Err("Install the optional reviewed recovery helper first.".into());
    }
    if std::fs::metadata(&script).map_or(true, |m| m.len() != HELPER.len() as u64)
        || std::fs::read(&script).map_or(true, |b| b != HELPER) {
        return Err("Recovery helper differs from the reviewed version; refusing elevation.".into());
    }
    let powershell = known_folder(CSIDL_SYSTEM as i32)?.join("WindowsPowerShell").join("v1.0").join("powershell.exe");
    let mut params = std::ffi::OsString::from("-NoProfile -File \"");
    params.push(script.as_os_str());
    params.push(format!("\" -ParentPid {}", std::process::id()));
    let (verb, exe, args, cwd) = (wide("runas".as_ref()), wide(powershell.as_os_str()), wide(&params), wide(dir.as_os_str()));
    // Explicit user click; Windows displays the normal UAC consent dialog.
    // No shell command, arbitrary executable path, execution-policy bypass, or
    // account token is supplied.
    let result = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), exe.as_ptr(), args.as_ptr(), cwd.as_ptr(), 1) };
    if result as isize <= 32 {
        return Err("Recovery launch was cancelled or failed.".into());
    }
    Ok(())
}

impl RustCord {
    pub fn network_recovery_ui(&mut self, ctx: &egui::Context) {
        if self.demo { return; }
        let since = match self.screen {
            Screen::Login if self.login_view.as_ref().is_some_and(|v| !v.document_arrived()) => self.login_opened_at,
            Screen::Main if matches!(self.conn, ConnState::Connecting | ConnState::Reconnecting(_)) => self.recovery_since,
            _ => None,
        };
        let Some(since) = since else { return };
        if since.elapsed() < DELAY {
            ctx.request_repaint_after(DELAY.saturating_sub(since.elapsed()));
            return;
        }
        egui::TopBottomPanel::top("network_recovery_hint").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Discord connection is taking longer than expected.");
                if ui.button("Check connection / recover").clicked() {
                    self.login.recovery_note = Some(match launch() {
                        Ok(()) => "Recovery helper opened; it checks direct access before starting WinDivert.".into(),
                        Err(e) => e,
                    });
                }
                if ui.button("Optional helper setup").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(INSTRUCTIONS));
                }
            });
            if let Some(note) = &self.login.recovery_note { ui.label(note); }
        });
    }
}
