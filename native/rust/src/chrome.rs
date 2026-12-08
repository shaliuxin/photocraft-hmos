//! Synchronize the editor's theme with the platform window, without per-frame notifications.
use photocraft_ui_egui::theme::AppTheme;

/// Convert host pixels into egui points while rejecting invalid geometry from the UI bridge.
pub fn titlebar_geometry(right_px: f32, height_px: f32, scale: f32) -> egui::Vec2 {
    if !scale.is_finite() || scale <= 0.0 {
        return egui::Vec2::ZERO;
    }
    egui::vec2((right_px / scale).max(0.0), (height_px / scale).max(0.0))
}

#[derive(Default)]
pub struct ChromeSync {
    sent: Option<AppTheme>,
}

impl ChromeSync {
    pub fn invalidate(&mut self) {
        self.sent = None;
    }

    pub fn update(&mut self, theme: &AppTheme) -> Option<String> {
        if self.sent.as_ref() == Some(theme) {
            return None;
        }
        // The chrome colour is the title-bar background ArkTS paints; 0.24.1 keeps it
        // in the theme's resolved token set instead of a static CSS constant.
        let chrome = theme.tokens().chrome;
        let color = format!(
            "#{:02X}{:02X}{:02X}",
            chrome.r(),
            chrome.g(),
            chrome.b()
        );
        self.sent = Some(theme.clone());
        Some(color)
    }
}

#[cfg(test)]
#[path = "../tests/unit/chrome.rs"]
mod tests;
