//! HarmonyOS colour scheme (Configuration.colorMode) for PhotoCraft's Auto appearance mode.
//!
//! ArkTS publishes `dark` / `light` at init and on `onConfigurationUpdate`. The native worker
//! stores the latest value; the frame loop feeds it to egui RawInput, and the app's frame logic
//! applies it to the chrome. egui's own repaint callback wakes the worker on a change, so no
//! explicit wake handle is needed here.

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const UNKNOWN: u8 = 0;
const DARK: u8 = 1;
const LIGHT: u8 = 2;

#[derive(Clone)]
pub struct Appearance {
    value: Arc<AtomicU8>,
}

impl Appearance {
    pub fn new(initial: Option<egui::Theme>) -> Self {
        let appearance = Self {
            value: Arc::new(AtomicU8::new(code_of(initial))),
        };
        appearance
    }

    pub fn from_token(token: &str) -> Self {
        Self::new(parse_token(token))
    }

    pub fn publish(&self, theme: Option<egui::Theme>) {
        self.value.swap(code_of(theme), Ordering::Relaxed);
    }

    pub fn publish_token(&self, token: &str) {
        self.publish(parse_token(token));
    }

    pub fn current(&self) -> Option<egui::Theme> {
        decode(self.value.load(Ordering::Relaxed))
    }
}

pub fn parse_token(token: &str) -> Option<egui::Theme> {
    match token.trim().to_ascii_lowercase().as_str() {
        "dark" => Some(egui::Theme::Dark),
        "light" => Some(egui::Theme::Light),
        _ => None,
    }
}

fn code_of(theme: Option<egui::Theme>) -> u8 {
    match theme {
        Some(egui::Theme::Dark) => DARK,
        Some(egui::Theme::Light) => LIGHT,
        None => UNKNOWN,
    }
}

fn decode(code: u8) -> Option<egui::Theme> {
    match code {
        DARK => Some(egui::Theme::Dark),
        LIGHT => Some(egui::Theme::Light),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "../tests/unit/appearance.rs"]
mod tests;
