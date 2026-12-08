//! Use the actual platform UI-language API and the production (non-cfg(test)) Auto path.
#![cfg(not(target_arch = "wasm32"))]

use egui_kittest::{Harness, kittest::Queryable};
use photocraft_ui_egui::{PhotocraftApp, i18n};

#[test]
fn native_first_launch_follows_os_ui_preferences() {
    let tags: Vec<String> = match std::env::var("PHOTOCRAFT_LOCALE").ok().filter(|tag| !tag.trim().is_empty()) {
        Some(tag) => vec![tag],
        None => sys_locale::get_locales().take(64).collect(),
    };
    let expected = tags
        .iter()
        .filter(|tag| tag.len() <= 128 && tag.trim().bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'@')))
        .find_map(|tag| i18n::lang_from_tag(tag.trim()))
        .unwrap_or(i18n::Lang::EN);
    eprintln!("native UI-language preferences: {tags:?}; resolved: {}", expected.code());
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_max_steps(64).build_eframe(|cc| {
        PhotocraftApp::setup_context(&cc.egui_ctx, Default::default());
        PhotocraftApp::with_context(cc.egui_ctx.clone(), photocraft_engine::Session::new(), Default::default())
    });
    h.run_steps(4);
    assert_eq!(h.state().session.prefs().interface.language, "auto");
    assert_eq!(i18n::current(), expected, "native language preferences: {tags:?}");
    // The craft menu bar appends the English label's letter in parentheses after a title with
    // no ASCII letter or digit ("文件(F)", as Windows menus do in those languages; see
    // craft-libs' `menu::bar::keys`). Mirror that suffix here so the query matches the label
    // the bar draws: kittest's `query_by_label` is an exact match, so "文件" alone would never
    // find "文件(F)".
    let bare = i18n::tr(expected, "File");
    let shown = if bare.chars().any(|c| c.is_ascii_alphanumeric()) {
        bare.to_owned()
    } else {
        format!("{bare}(F)")
    };
    assert!(h.query_by_label(&shown).is_some(), "the first-launch menu must use the OS UI language (File heading {shown:?})");
}
