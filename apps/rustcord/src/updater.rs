//! Upstream executable updates are deliberately unavailable in DIsRust.
//! Only manually reviewed releases from this fork may be installed.
use std::path::PathBuf;

pub const RELEASES_PAGE: &str = "https://github.com/xiwanchik/DIsRust/releases";

// Kept for the existing UI's status display until the update UI is retired.
#[allow(dead_code)]
#[derive(Clone, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    UpToDate(chrono::DateTime<chrono::Local>),
    Downloading { version: String, done: u64, total: u64 },
    Installing(String),
    Ready(String),
    Failed(String),
}
impl Status {
    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. } | Self::Installing(_))
    }
}

/// No instance can be created by the application; there is no download or
/// process-launch implementation in this module.
pub struct Updater {
    _disabled: (),
}
impl Updater {
    pub fn start(_ctx: &eframe::egui::Context) -> Option<Self> { None }
    pub fn status(&self) -> Status { Status::Idle }
    pub fn enabled(&self) -> bool { false }
    pub fn set_enabled(&mut self, _on: bool) {}
    pub fn check_now(&self) {}
    pub fn title_bar_button(&self) -> Option<bool> { None }
    pub fn exe(&self) -> PathBuf { std::env::current_exe().unwrap_or_default() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn upstream_updater_cannot_start() {
        assert!(super::Updater::start(&eframe::egui::Context::default()).is_none());
    }
}
