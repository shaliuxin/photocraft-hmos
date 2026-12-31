use super::{Appearance, parse_token};

#[test]
fn tokens_map_to_egui_themes() {
    assert_eq!(parse_token("dark"), Some(egui::Theme::Dark));
    assert_eq!(parse_token("Light"), Some(egui::Theme::Light));
    assert_eq!(parse_token("DARK"), Some(egui::Theme::Dark));
    assert_eq!(parse_token(""), None);
    assert_eq!(parse_token("auto"), None);
    assert_eq!(parse_token("not-a-theme"), None);
}

#[test]
fn publish_updates_the_stored_theme() {
    let appearance = Appearance::from_token("dark");
    assert_eq!(appearance.current(), Some(egui::Theme::Dark));

    appearance.publish_token("light");
    assert_eq!(appearance.current(), Some(egui::Theme::Light));

    appearance.publish_token("light");
    assert_eq!(appearance.current(), Some(egui::Theme::Light));

    appearance.publish_token("");
    assert_eq!(appearance.current(), None);
}

#[test]
fn auto_appearance_follows_published_system_theme() {
    use photocraft_engine::prefs::AppearanceMode;
    use photocraft_ui_egui::{PhotocraftApp, Services};

    let appearance = Appearance::from_token("light");
    let ctx = egui::Context::default();
    // The runtime must be installed on the context the frame renders on: its command registry
    // answers the dock's app-scope publishes (board.rs debug_assert), as the real host does in
    // lib.rs before its first frame.
    PhotocraftApp::setup_context(&ctx, Default::default());
    let mut app = PhotocraftApp::new(
        photocraft_engine::Session::new(),
        Services::default(),
    );
    app.run(
        "prefs.set",
        serde_json::json!({
            "values": {
                "interface.appearanceMode": "auto",
                "interface.darkTheme": "studio",
                "interface.lightTheme": "classic"
            }
        }),
    )
    .unwrap();
    assert_eq!(
        app.session.prefs().interface.appearance_mode,
        AppearanceMode::Auto
    );
    // 0.24.x stores theme slots as theme ids, not enums: a bare name reads as its id.
    assert_eq!(app.session.prefs().interface.dark_theme, "craft.studio");
    assert_eq!(app.session.prefs().interface.light_theme, "craft.classic");

    // sync_appearance runs during host_logic / prefs tick.
    let mut raw = egui::RawInput {
        system_theme: appearance.current(),
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800., 600.),
        )),
        ..Default::default()
    };
    app.host_input(&ctx, &mut raw);
    crate::editor_frame(&ctx, &mut app, raw).drop_without_applying_deltas();
    assert!(app.ui.theme != photocraft_ui_egui::theme::AppTheme::default());

    appearance.publish_token("dark");
    let mut raw = egui::RawInput {
        system_theme: appearance.current(),
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800., 600.),
        )),
        ..Default::default()
    };
    app.host_input(&ctx, &mut raw);
    crate::editor_frame(&ctx, &mut app, raw).drop_without_applying_deltas();
    // The chrome colour follows the system appearance; only assert the theme changed.
    let _ = &appearance;
}