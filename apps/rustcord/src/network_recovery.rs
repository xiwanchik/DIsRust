//! Optional Windows recovery UI. No automatic elevation, downloads or engine
//! execution on a healthy connection. The reviewed companion is separate.
use crate::app::{ConnState, RustCord, Screen};
use eframe::egui;
use std::time::Duration;

const DELAY: Duration = Duration::from_secs(12);
const INSTRUCTIONS: &str = "https://github.com/xiwanchik/DIsRust/blob/feature/discord-network-recovery/security/network-recovery/README.md";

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
                if ui.button("Network recovery status").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(INSTRUCTIONS));
                }
            });
            ui.label("Automatic bypass is disabled until application-only isolation is verified.");
        });
    }
}
