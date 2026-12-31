use super::*;
fn frame(ctx: &egui::Context, text: &mut String, events: Vec<Event>) -> egui::PlatformOutput {
    frame_editor(ctx, text, events, egui::Id::new("editor"))
}
fn frame_editor(
    ctx: &egui::Context,
    text: &mut String,
    events: Vec<Event>,
    id: egui::Id,
) -> egui::PlatformOutput {
    let raw = egui::RawInput {
        events,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(600., 400.),
        )),
        ..Default::default()
    };
    let _ = ctx.run_logic(&raw, |_| {});
    let mut output = ctx.run_ui(raw, |ui| {
        ui.add(egui::TextEdit::singleline(text).id(id));
    });
    output.textures_delta.clear();
    output.platform_output
}
fn command(
    sync: &mut ImeSync,
    ctx: &egui::Context,
    kind: &str,
    text: &str,
    count: usize,
) -> Vec<Event> {
    let mut events = vec![];
    sync.input(
        ctx,
        None,
        crate::input::Input {
            kind: kind.into(),
            text: text.into(),
            count,
            focus: sync.last.as_ref().unwrap().focus.clone(),
            ..Default::default()
        },
        &mut events,
    );
    events
}
#[test]
fn help_search_automatic_focus_opens_keyboard_once_and_accepts_ime() {
    let ctx = egui::Context::default();
    let id = egui::Id::new("help-menu-search").with("field");
    let mut text = String::new();
    let mut sync = ImeSync::default();
    frame_editor(&ctx, &mut text, vec![], id);
    for _ in 0..2 {
        ctx.memory_mut(|m| m.request_focus(id));
        let out = frame_editor(&ctx, &mut text, vec![], id);
        sync.update(&ctx, &out, None);
        assert_eq!(sync.last.as_ref().unwrap().show_request, 1);
        let events = command(&mut sync, &ctx, "ime_commit", "你", 0);
        let out = frame_editor(&ctx, &mut text, events, id);
        sync.update(&ctx, &out, None);
        assert_eq!(
            sync.last.as_ref().unwrap().show_request,
            1,
            "typing must not request the keyboard again"
        );
        ctx.memory_mut(|m| m.surrender_focus(id));
        let out = frame_editor(&ctx, &mut text, vec![], id);
        sync.update(&ctx, &out, None);
        assert!(!sync.last.as_ref().unwrap().active);
    }
    assert_eq!(text, "你你");
}

#[test]
fn real_text_edit_accepts_composition_commit_unicode_delete_and_rejects_stale_focus() {
    let ctx = egui::Context::default();
    let mut text = String::new();
    let mut sync = ImeSync::default();
    frame(&ctx, &mut text, vec![]);
    ctx.memory_mut(|m| m.request_focus(egui::Id::new("editor")));
    let out = frame(&ctx, &mut text, vec![]);
    assert!(out.ime.is_some());
    assert!(sync.update(&ctx, &out, None).is_some());
    assert_eq!(
        sync.last.as_ref().unwrap().show_request,
        0,
        "automatic focus must not open the keyboard"
    );
    sync.pointer_input(&[Event::PointerButton {
        pos: ctx
            .read_response(egui::Id::new("editor"))
            .unwrap()
            .rect
            .right_center()
            - egui::vec2(2., 0.),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    sync.update(&ctx, &out, None);
    assert_eq!(sync.last.as_ref().unwrap().show_request, 1);
    let old_focus = sync.last.as_ref().unwrap().focus.clone();
    for (kind, value, expected) in [
        ("ime_preedit", "ni", "ni"),
        ("ime_preedit", "你好", "你好"),
        ("ime_commit", "你好😀", "你好😀"),
    ] {
        let events = command(&mut sync, &ctx, kind, value, 0);
        let out = frame(&ctx, &mut text, events);
        sync.update(&ctx, &out, None);
        assert_eq!(text, expected);
    }
    assert_eq!(
        sync.last.as_ref().unwrap().end,
        4,
        "HarmonyOS selection uses UTF-16 offsets"
    );
    let events = command(&mut sync, &ctx, "ime_delete_left", "", 2);
    let out = frame(&ctx, &mut text, events);
    sync.update(&ctx, &out, None);
    assert_eq!(text, "你好");
    sync.suspend();
    let out = frame(&ctx, &mut text, vec![]);
    sync.update(&ctx, &out, None);
    assert_ne!(sync.last.as_ref().unwrap().focus, old_focus);
    let mut events = vec![];
    sync.input(
        &ctx,
        None,
        crate::input::Input {
            kind: "ime_commit".into(),
            focus: old_focus,
            text: "stale".into(),
            ..Default::default()
        },
        &mut events,
    );
    assert!(events.is_empty());
    ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("editor")));
    let out = frame(&ctx, &mut text, vec![]);
    sync.update(&ctx, &out, None);
    assert!(!sync.last.as_ref().unwrap().active);
}

#[test]
fn canvas_type_session_opens_ime_and_accepts_composition_and_unicode_deletion() {
    use photocraft_engine::doc::{LayerContent, LayerId};
    use photocraft_ui_egui::{PhotocraftApp, Services};
    let ctx = egui::Context::default();
    // 0.25.0: reveal_canvas_caret reads canvas::active_view, which resolves the canvas
    // space through the framework ToolHost on the app's own context — per-ctx session
    // state that only a frame running on that context fills. Build the app on the context
    // the frames render on and install the runtime first, as the real host does before
    // its first frame.
    PhotocraftApp::setup_context(&ctx, Default::default());
    let mut app = PhotocraftApp::with_context(
        ctx.clone(),
        photocraft_engine::Session::new(),
        Services::default(),
    );
    app.ui.tool = photocraft_ui_egui::state::Tool::Type;
    app.run("file.new", serde_json::json!({"width":128,"height":128}))
        .unwrap();
    let layer = app
        .run(
            "type.create",
            serde_json::json!({"text":"", "size":24,"x":10,"y":30}),
        )
        .unwrap()["layer"]
        .as_u64()
        .unwrap();
    // 0.25.0: the framework's IME engine (craft-libs ui-contract runtime/ime.rs) takes
    // IME events out of the raw input only while a framework editor owns the IME, and
    // ownership comes from the editor holding the keyboard (the focus system's text root,
    // resolved at the end hook and handed to the engine at the next begin hook). Every
    // production path that opens a type edit asks for that keyboard — begin_edit ->
    // focus_editor -> take_editor_focus -> focus::request(Doc(TYPE_EDITOR)) — so the test
    // opens the session through the same public production entry the Layers panel's edit
    // uses instead of installing the TextEdit state by hand, which left the editor without
    // the keyboard and every composition event undelivered.
    photocraft_ui_egui::type_tool::edit_active(&mut app, &ctx)
        .expect("the created type layer is the active one");
    // A canvas pass must have run before active_view can answer. The view's rect is the
    // canvas on screen inside the rulers: 0.24.x's ViewXform::active read the host-settable
    // `last_canvas_rect` (the old test pinned it to a 100x40 band so a caret at y 30-54
    // poked below its bottom edge), while 0.25.0 reads the framework's shown space — so
    // the caret geometry below is relative to what a real frame produces.
    let render = |app: &mut PhotocraftApp, events: Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200., 800.),
            )),
            ..Default::default()
        };
        app.host_input(&ctx, &mut raw);
        let _ = ctx.run_logic(&raw, |ctx| app.host_logic(ctx));
        let mut output = ctx.run_ui(raw, |ui| app.host_ui(ui));
        output.textures_delta.clear();
    };
    for _ in 0..4 {
        render(&mut app, vec![]);
    }
    let region = photocraft_ui_egui::canvas::active_view(&app)
        .expect("a canvas pass ran on ctx")
        .rect;
    // A caret below the canvas's bottom edge must scroll the view down to reveal it.
    let rect = egui::Rect::from_min_size(
        egui::pos2(region.center().x, region.bottom() - 10.),
        egui::vec2(1., 30.),
    );
    let mut output = egui::PlatformOutput::default();
    output.ime = Some(egui::output::IMEOutput {
        owner: egui::Id::new("test-type"),
        context_generation: 0,
        purpose: egui::IMEPurpose::Normal,
        rect,
        cursor_rect: rect,
        should_interrupt_composition: false,
        reset_request: None,
        change_cause: egui::ImeChangeCause::Other,
        surrounding_text: egui::output::IMESurroundingText::default(),
    });
    let mut sync = ImeSync::default();
    sync.update(&ctx, &output, Some(&app));
    assert_eq!(sync.last.as_ref().unwrap().show_request, 1);
    let before = app.ui.views[app.session.active_index().unwrap()].center[1];
    assert!(reveal_canvas_caret(&mut app, &output));
    assert!(app.ui.views[app.session.active_index().unwrap()].center[1] > before);
    // A caret fully inside the visible band leaves the view alone.
    let visible = region.shrink(20.);
    let mut inside = output.clone();
    inside.ime.as_mut().unwrap().rect = visible;
    inside.ime.as_mut().unwrap().cursor_rect = visible;
    assert!(!reveal_canvas_caret(&mut app, &inside));
    for (kind, text, count, expected) in [
        ("ime_preedit", "ni", 0, "ni"),
        ("ime_commit", "你好😀", 0, "你好😀"),
        ("ime_delete_left", "", 2, "你好"),
    ] {
        // The framework's IME engine guards the keys that end a composition (Backspace,
        // Delete, Enter, Escape, Space) for one frame after a commit (craft-libs
        // ui-contract runtime/ime.rs, GUARD_FRAMES = 1): the commit raises the guard during
        // its frame, and the next frame's input hook drops those keys, then clears the guard.
        // The production event loop runs idle frames between input batches, so a real
        // Backspace never lands in that guarded frame; a driver that feeds exactly one frame
        // per batch does, and the delete item's Backspace would be dropped. Run an idle frame
        // before each batch, as the production loop and the framework's own commit_tests
        // `frames` helper (two frames per event) do.
        {
            let mut idle = super::super::editor_frame(&ctx, &mut app, egui::RawInput::default());
            idle.textures_delta.clear();
        }
        let mut events = vec![];
        sync.input(
            &ctx,
            Some(&mut app),
            crate::input::Input {
                kind: kind.into(),
                text: text.into(),
                count,
                focus: sync.last.as_ref().unwrap().focus.clone(),
                ..Default::default()
            },
            &mut events,
        );
        let raw = egui::RawInput {
            events,
            ..Default::default()
        };
        // 0.24.1: type_tool::handle_keys is gone; IME events are consumed by the
        // framework editor during a full app frame (host_logic + host_ui).
        let mut frame = super::super::editor_frame(&ctx, &mut app, raw);
        frame.textures_delta.clear();
        let LayerContent::Text(value) = &app
            .session
            .active()
            .unwrap()
            .doc
            .layer(LayerId(layer))
            .unwrap()
            .content
        else {
            panic!("text layer")
        };
        assert_eq!(value.text, expected);
        sync.update(&ctx, &output, Some(&app));
    }
}
