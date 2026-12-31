#[test]
fn hardware_shortcuts_use_current_input_once_and_keep_modifiers() {
    use photocraft_ui_egui::{PhotocraftApp, Services, state::Tool};
    use std::sync::{Arc, Mutex};
    let writes = Arc::new(Mutex::new(Vec::new()));
    let seen = writes.clone();
    let ctx = egui::Context::default();
    // The runtime must be installed on the context the frame renders on: its command registry
    // answers the dock's app-scope publishes (board.rs debug_assert), as the real host does in
    // lib.rs before its first frame.
    PhotocraftApp::setup_context(&ctx, Default::default());
    // Since 0.24.1 every file pick goes through craft's host::Files trait (on device the ArkTS
    // side answers the save dialog). The old `default_save` hook has no consumer in 0.25.0, so
    // the headless test answers the Ctrl+S save pick through the seam the app actually uses:
    // a scripted Files that settles the pick with a path, which the per-frame
    // `poll_file_dialog` then turns into the export + write.
    let files: Arc<dyn craft::host::Files> = Arc::new(craft::host::ScriptedFiles::answering([
        craft::host::Picked::Saved {
            path: "/local/keyboard.psd".into(),
            file_type: None,
        },
    ]));
    let mut app = PhotocraftApp::new(
        photocraft_engine::Session::new(),
        Services {
            files: Some(files),
            export: Some(Box::new(|_, _, _| Ok((vec![1], Vec::new())))),
            write: Some(Box::new(move |name, _| {
                seen.lock().unwrap().push(name.to_owned());
                Ok(())
            })),
            ..Default::default()
        },
    );
    app.run("file.new", serde_json::json!({"width": 16, "height": 16}))
        .unwrap();
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    let mut input = super::input::State::default();
    let mut events = Vec::new();
    let frame =
        |app: &mut PhotocraftApp, _input: &super::input::State, events: &mut Vec<egui::Event>| {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 800.),
                )),
                events: std::mem::take(events),
                ..Default::default()
            };
            app.host_input(&ctx, &mut raw);
            super::editor_frame(&ctx, app, raw).drop_without_applying_deltas();
        };
    for _ in 0..3 {
        frame(&mut app, &input, &mut events);
    }
    app.ui.tool = Tool::Brush;
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2021,"text":"e"}"#).unwrap(),
        1.,
        &mut events,
    );
    // The tool shortcut resolves on the frame after the key event reaches the runtime's input
    // state (a two-frame contract): the delivery frame still shows the old tool.
    frame(&mut app, &input, &mut events);
    frame(&mut app, &input, &mut events);
    assert_eq!(app.ui.tool, Tool::Eraser);
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2021,"action":1}"#).unwrap(),
        1.,
        &mut events,
    );
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true}"#).unwrap(),
        1.,
        &mut events,
    );
    // Same two-frame contract for the chord, and the save pick's answer is polled on a frame of
    // its own before the bytes reach the write service.
    frame(&mut app, &input, &mut events);
    frame(&mut app, &input, &mut events);
    assert_eq!(writes.lock().unwrap().as_slice(), &["/local/keyboard.psd"]);
    assert!(!app.session.active().unwrap().is_dirty());
    frame(&mut app, &input, &mut events);
    assert!(ctx.input(|i| i.modifiers.ctrl));
    assert_eq!(writes.lock().unwrap().len(), 1);
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true,"action":1}"#).unwrap(),
        1.,
        &mut events,
    );
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2072,"action":1}"#).unwrap(),
        1.,
        &mut events,
    );
    frame(&mut app, &input, &mut events);
    assert!(!ctx.input(|i| i.modifiers.ctrl));
}
#[test]
fn direct_egui_close_is_returned_to_unsaved_guard_before_termination() {
    use photocraft_ui_egui::{PhotocraftApp, Services};
    let ctx = egui::Context::default();
    // The runtime must be installed on the context the frame renders on: its command registry
    // answers the dock's app-scope publishes (board.rs debug_assert), as the real host does in
    // lib.rs before its first frame.
    PhotocraftApp::setup_context(&ctx, Default::default());
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Services::default());
    app.run("file.new", serde_json::json!({"width": 16, "height": 16}))
        .unwrap();
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    assert_eq!(
        super::close_action(false, &[egui::ViewportCommand::Close]),
        super::CloseAction::Request
    );
    let mut raw = egui::RawInput::default();
    raw.viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .events
        .push(egui::ViewportEvent::Close);
    let mut output = super::editor_frame(&ctx, &mut app, raw);
    let commands = output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .unwrap()
        .commands
        .clone();
    output.textures_delta.clear();
    assert_eq!(
        super::close_action(true, &commands),
        super::CloseAction::Cancel
    );
    assert!(app.session.active().unwrap().is_dirty());
    assert_eq!(super::close_action(true, &[]), super::CloseAction::Confirm);
}
#[test]
fn probe_ctrl_s_filesave_diagnosis() {
    use photocraft_ui_egui::{PhotocraftApp, Services};
    use std::sync::{Arc, Mutex};
    let writes = Arc::new(Mutex::new(Vec::new()));
    let seen = writes.clone();
    let ctx = egui::Context::default();
    PhotocraftApp::setup_context(&ctx, Default::default());
    let mut app = PhotocraftApp::new(
        photocraft_engine::Session::new(),
        Services {
            default_save: Some(Box::new(|_, _| Ok("/local/keyboard.psd".into()))),
            export: Some(Box::new(|_, _, _| Ok((vec![1], Vec::new())))),
            write: Some(Box::new(move |name, _| {
                seen.lock().unwrap().push(name.to_owned());
                Ok(())
            })),
            ..Default::default()
        },
    );
    app.run("file.new", serde_json::json!({"width": 16, "height": 16}))
        .unwrap();
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    let mut input = super::input::State::default();
    let mut events = Vec::new();
    let frame = |app: &mut PhotocraftApp, events: &mut Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            events: std::mem::take(events),
            ..Default::default()
        };
        app.host_input(&ctx, &mut raw);
        super::editor_frame(&ctx, app, raw).drop_without_applying_deltas();
    };
    for _ in 0..3 {
        frame(&mut app, &mut events);
    }
    // 0. Cleanest discrimination: synthetic full Ctrl+S sequence FIRST, right after warmup,
    //    before any real-path push can prime the keys-pass state.
    let platform0 = craft::keymap::egui::platform(&ctx);
    let chord0 = craft::keymap::Chord::new(
        craft::keymap::Mods::from_egui(&egui::Modifiers { ctrl: true, ..Default::default() }, platform0),
        craft::keymap::Key::S,
    );
    let (s_key0, s_mods0) = chord0.to_egui_input(platform0);
    events.push(egui::Event::ModifiersChanged(s_mods0));
    events.push(egui::Event::Key { key: s_key0, physical_key: Some(s_key0), pressed: true, repeat: false, modifiers: s_mods0 });
    events.push(egui::Event::Key { key: s_key0, physical_key: Some(s_key0), pressed: false, repeat: false, modifiers: s_mods0 });
    events.push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    for i in 0..4 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE 0 clean synthetic Ctrl+S frame {i}: writes={:?} status={:?}",
            writes.lock().unwrap(),
            app.ui.status
        );
    }
    // 1. What does the runtime keymap hold for file.save and edit.undo?
    let save_ref = craft::keymap::CommandRef::new("file.save");
    let undo_ref = craft::keymap::CommandRef::new("edit.undo");
    let save_bindings: Vec<String> = craft::ui::runtime::commands::bindings(&ctx, &save_ref)
        .iter()
        .map(|b| b.to_string())
        .collect();
    let undo_bindings: Vec<String> = craft::ui::runtime::commands::bindings(&ctx, &undo_ref)
        .iter()
        .map(|b| b.to_string())
        .collect();
    eprintln!("PROBE keymap bindings file.save = {save_bindings:?}");
    eprintln!("PROBE keymap bindings edit.undo = {undo_bindings:?}");
    // 1b. Who holds the Ctrl+S chord? And does the binding match a synthetic Ctrl+S press?
    let platform = craft::keymap::egui::platform(&ctx);
    eprintln!("PROBE platform = {platform:?}");
    let egui_mods = egui::Modifiers { ctrl: true, ..Default::default() };
    let craft_mods = craft::keymap::Mods::from_egui(&egui_mods, platform);
    eprintln!("PROBE craft mods for ctrl press = cmd:{} ctrl:{} alt:{} shift:{}", craft_mods.cmd, craft_mods.ctrl, craft_mods.alt, craft_mods.shift);
    let chord = craft::keymap::Chord::new(craft_mods, craft::keymap::Key::S);
    let holder = craft::ui::runtime::commands::holder(&ctx, &chord);
    eprintln!("PROBE holder of Ctrl+S chord = {holder:?}");
    let plain_chord = craft::keymap::Chord::new(craft::keymap::Mods::NONE, craft::keymap::Key::E);
    eprintln!("PROBE holder of plain E chord = {:?}", craft::ui::runtime::commands::holder(&ctx, &plain_chord));
    // Direct match: does the keymap's file.save binding match a synthetic Ctrl+S press?
    for b in craft::ui::runtime::commands::bindings(&ctx, &save_ref) {
        if let Some(chord) = b.trigger.chord() {
            let matched = craft::keymap::egui::matches(&chord, egui::Key::S, &egui_mods, platform);
            eprintln!("PROBE binding {b:?} chord {chord:?} matches Ctrl+S press: {matched}");
        }
    }
    // 2. Push Ctrl+S press through the host input path, run 5 frames, report each.
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..5 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE frame {i}: writes={:?} dirty={:?} status={:?} tool={:?}",
            writes.lock().unwrap(),
            app.session.active().map(|s| s.is_dirty()),
            app.ui.status,
            app.ui.tool
        );
    }
    // 3. Now push the release too and run 3 more frames.
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true,"action":1}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE after-release frame {i}: writes={:?} status={:?}",
            writes.lock().unwrap(),
            app.ui.status
        );
    }
    // 4. Control: does a plain letter fire in this same environment? 'e' should pick the eraser tool.
    app.ui.tool = photocraft_ui_egui::state::Tool::Brush;
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2021,"text":"e"}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!("PROBE plain-e frame {i}: tool={:?}", app.ui.tool);
    }
    // 5. Does any modified chord fire? Try Ctrl+Z (edit.undo), observed via status only.
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2042,"ctrl":true}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!("PROBE ctrl-z frame {i}: status={:?}", app.ui.status);
    }
    // 5b. Control: call file.save directly through the app — does the command itself run?
    let run_result = app.run("file.save", serde_json::json!({}));
    eprintln!("PROBE direct app.run(file.save) = {run_result:?}; writes={:?}", writes.lock().unwrap());
    // 6. What does egui's own input state hold after the Ctrl+S press frames?
    eprintln!(
        "PROBE ctx.input after all: modifiers ctrl={} cmd={} shift={} alt={}",
        ctx.input(|i| i.modifiers.ctrl),
        ctx.input(|i| i.modifiers.command),
        ctx.input(|i| i.modifiers.shift),
        ctx.input(|i| i.modifiers.alt)
    );
    let keys_in_input: Vec<String> = ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed, .. } => Some(format!("{key:?} pressed={pressed}")),
                _ => None,
            })
            .collect()
    });
    eprintln!("PROBE leftover key events in ctx.input: {keys_in_input:?}");
    // 7. Decisive: synthesize the harness-style 4-event sequence for Ctrl+S directly into egui
    //    events, bypassing the host input layer, and see whether the keys pass fires file.save.
    let platform2 = craft::keymap::egui::platform(&ctx);
    let (s_key, s_mods) = chord.to_egui_input(platform2);
    eprintln!("PROBE synthetic Ctrl+S: key={s_key:?} mods=ctrl:{} command:{} mac_cmd:{}", s_mods.ctrl, s_mods.command, s_mods.mac_cmd);
    events.push(egui::Event::ModifiersChanged(s_mods));
    events.push(egui::Event::Key { key: s_key, physical_key: Some(s_key), pressed: true, repeat: false, modifiers: s_mods });
    events.push(egui::Event::Key { key: s_key, physical_key: Some(s_key), pressed: false, repeat: false, modifiers: s_mods });
    events.push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    for i in 0..4 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE synthetic Ctrl+S frame {i}: writes={:?} dirty={:?} status={:?}",
            writes.lock().unwrap(),
            app.session.active().map(|s| s.is_dirty()),
            app.ui.status
        );
    }
    // 8. Bisection: which part of the synthetic sequence makes it fire?
    // 8a. press ONLY (no release, no ModifiersChanged-NONE) — like the plain 'e' that fires.
    app.ui.status = String::new();
    events.push(egui::Event::Key { key: s_key, physical_key: Some(s_key), pressed: true, repeat: false, modifiers: s_mods });
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!("PROBE 8a press-only frame {i}: writes={:?} status={:?}", writes.lock().unwrap(), app.ui.status);
    }
    // 8b. ModifiersChanged + press in one frame, release + NONE in the next.
    app.ui.status = String::new();
    events.push(egui::Event::ModifiersChanged(s_mods));
    events.push(egui::Event::Key { key: s_key, physical_key: Some(s_key), pressed: true, repeat: false, modifiers: s_mods });
    frame(&mut app, &mut events);
    eprintln!("PROBE 8b frame 0 (press): writes={:?} status={:?}", writes.lock().unwrap(), app.ui.status);
    events.push(egui::Event::Key { key: s_key, physical_key: Some(s_key), pressed: false, repeat: false, modifiers: s_mods });
    events.push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    for i in 1..3 {
        frame(&mut app, &mut events);
        eprintln!("PROBE 8b frame {i} (release): writes={:?} status={:?}", writes.lock().unwrap(), app.ui.status);
    }
}
#[test]
fn probe_hover_then_ctrl_s() {
    use photocraft_ui_egui::{PhotocraftApp, Services};
    use std::sync::{Arc, Mutex};
    let writes = Arc::new(Mutex::new(Vec::new()));
    let seen = writes.clone();
    let ctx = egui::Context::default();
    PhotocraftApp::setup_context(&ctx, Default::default());
    let mut app = PhotocraftApp::new(
        photocraft_engine::Session::new(),
        Services {
            default_save: Some(Box::new(|_, _| Ok("/local/keyboard.psd".into()))),
            export: Some(Box::new(|_, _, _| Ok((vec![1], Vec::new())))),
            write: Some(Box::new(move |name, _| {
                seen.lock().unwrap().push(name.to_owned());
                Ok(())
            })),
            ..Default::default()
        },
    );
    app.run("file.new", serde_json::json!({"width": 16, "height": 16}))
        .unwrap();
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    let mut input = super::input::State::default();
    let mut events = Vec::new();
    let frame = |app: &mut PhotocraftApp, events: &mut Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            events: std::mem::take(events),
            ..Default::default()
        };
        app.host_input(&ctx, &mut raw);
        super::editor_frame(&ctx, app, raw).drop_without_applying_deltas();
    };
    for _ in 0..3 {
        frame(&mut app, &mut events);
    }
    // Hover the pointer over the canvas centre (the harness's Place::Canvas), settle, then Ctrl+S.
    let centre = egui::Pos2::new(640., 400.);
    events.push(egui::Event::PointerMoved(centre));
    for _ in 0..2 {
        frame(&mut app, &mut events);
    }
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..4 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE hover ctrl+s frame {i}: writes={:?} dirty={:?} status={:?}",
            writes.lock().unwrap(),
            app.session.active().map(|s| s.is_dirty()),
            app.ui.status
        );
    }
    // Also try a plain 'e' here to confirm the hover env still routes plain keys.
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2021,"text":"e"}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!("PROBE hover plain-e frame {i}: tool={:?}", app.ui.tool);
    }
}
#[test]
fn custom_host_exposes_font_definitions_before_platform_registration() {
    let ctx = egui::Context::default();
    photocraft_ui_egui::PhotocraftApp::setup_context(&ctx, Default::default());
    let mut textures = super::initialize_font_context(&ctx);
    textures.clear();
    assert!(ctx.fonts(|fonts| !fonts.definitions().font_data.is_empty()));
}
#[test]
fn probe_driver_bisect_ctrl_s() {
    use photocraft_ui_egui::{PhotocraftApp, Services};
    use std::sync::{Arc, Mutex};

    // One clean environment per variant; each sends the harness's exact 4-event Ctrl+S
    // sequence through the host's manual RawInput driver, varying predicted_dt and
    // physical_key. The harness (kittest) sets predicted_dt = step_dt (1/60) and sends
    // physical_key: None; the host's input path sends physical_key: Some(key).
    for (name, predicted_dt, physical_none) in [
        ("baseline(Some,predicted 0)", 0.0, false),
        ("None,predicted 0", 0.0, true),
        ("Some,predicted 1/60", 1.0 / 60.0, false),
        ("None,predicted 1/60", 1.0 / 60.0, true),
    ] {
        let writes = Arc::new(Mutex::new(Vec::new()));
        let seen = writes.clone();
        let ctx = egui::Context::default();
        PhotocraftApp::setup_context(&ctx, Default::default());
        let mut app = PhotocraftApp::new(
            photocraft_engine::Session::new(),
            Services {
                default_save: Some(Box::new(|_, _| Ok("/local/keyboard.psd".into()))),
                export: Some(Box::new(|_, _, _| Ok((vec![1], Vec::new())))),
                write: Some(Box::new(move |n, _| {
                    seen.lock().unwrap().push(n.to_owned());
                    Ok(())
                })),
                ..Default::default()
            },
        );
        app.run("file.new", serde_json::json!({"width": 16, "height": 16}))
            .unwrap();
        app.run("layer.new.layer", serde_json::json!({})).unwrap();
        let frame = |app: &mut PhotocraftApp, events: &mut Vec<egui::Event>| {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440., 900.),
                )),
                predicted_dt,
                events: std::mem::take(events),
                ..Default::default()
            };
            app.host_input(&ctx, &mut raw);
            super::editor_frame(&ctx, app, raw).drop_without_applying_deltas();
        };
        let mut warmup = Vec::new();
        for _ in 0..8 {
            frame(&mut app, &mut warmup);
        }
        // The harness's press() sequence, verbatim (tests.rs:125-131).
        let m = egui::Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let s = if physical_none { None } else { Some(egui::Key::S) };
        let mut events = vec![
            egui::Event::ModifiersChanged(m),
            egui::Event::Key {
                key: egui::Key::S,
                physical_key: s,
                pressed: true,
                repeat: false,
                modifiers: m,
            },
            egui::Event::Key {
                key: egui::Key::S,
                physical_key: s,
                pressed: false,
                repeat: false,
                modifiers: m,
            },
            egui::Event::ModifiersChanged(egui::Modifiers::NONE),
        ];
        for _ in 0..4 {
            frame(&mut app, &mut events);
        }
        eprintln!(
            "PROBE bisect {name}: writes={:?} status={:?}",
            writes.lock().unwrap(),
            app.ui.status
        );
        let _ = &mut events;
    }
}
#[test]
fn probe_dispatch_level_observation() {
    use photocraft_ui_egui::{PhotocraftApp, Services, state::Tool};
    use std::sync::{Arc, Mutex};
    let writes = Arc::new(Mutex::new(Vec::new()));
    let seen = writes.clone();
    let ctx = egui::Context::default();
    PhotocraftApp::setup_context(&ctx, Default::default());
    let mut app = PhotocraftApp::new(
        photocraft_engine::Session::new(),
        Services {
            default_save: Some(Box::new(|_, _| Ok("/local/keyboard.psd".into()))),
            export: Some(Box::new(|_, _, _| Ok((vec![1], Vec::new())))),
            write: Some(Box::new(move |name, _| {
                seen.lock().unwrap().push(name.to_owned());
                Ok(())
            })),
            ..Default::default()
        },
    );
    app.run("file.new", serde_json::json!({"width": 16, "height": 16}))
        .unwrap();
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    let mut input = super::input::State::default();
    let mut events = Vec::new();
    let frame = |app: &mut PhotocraftApp, events: &mut Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            events: std::mem::take(events),
            ..Default::default()
        };
        app.host_input(&ctx, &mut raw);
        super::editor_frame(&ctx, app, raw).drop_without_applying_deltas();
    };
    for _ in 0..3 {
        frame(&mut app, &mut events);
    }
    // Document state the dispatch gate reads: dirty flag, first history entry, source name.
    eprintln!(
        "PROBE dispatch doc: dirty={:?} history_first={:?} source_filename={:?}",
        app.session.active().map(|s| s.is_dirty()),
        app.session.active().map(|s| s.history.entries().first().cloned()),
        app.session.active().map(|s| s.source_filename.clone()),
    );
    photocraft_ui_egui::shortcut_dispatch::set_dry_run(&ctx, true);
    // 1. Plain 'e' through the real host input path, one frame at a time.
    app.ui.tool = Tool::Brush;
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2021,"text":"e"}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE dispatch plain-e frame {i}: tool={:?} log={:?}",
            app.ui.tool,
            photocraft_ui_egui::shortcut_dispatch::take_log(&ctx)
        );
    }
    // 2. Ctrl+S press through the real host input path (the hardware_shortcuts sequence).
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE dispatch ctrl-s press frame {i}: writes={:?} status={:?} log={:?}",
            writes.lock().unwrap(),
            app.ui.status,
            photocraft_ui_egui::shortcut_dispatch::take_log(&ctx)
        );
    }
    // 3. Ctrl+S release.
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true,"action":1}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..2 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE dispatch ctrl-s release frame {i}: writes={:?} log={:?}",
            writes.lock().unwrap(),
            photocraft_ui_egui::shortcut_dispatch::take_log(&ctx)
        );
    }
    // 4. Dry run OFF: the same sequence must reach the real execution path.
    photocraft_ui_egui::shortcut_dispatch::set_dry_run(&ctx, false);
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true}"#).unwrap(),
        1.,
        &mut events,
    );
    for i in 0..3 {
        frame(&mut app, &mut events);
        eprintln!(
            "PROBE dispatch ctrl-s real frame {i}: writes={:?} status={:?} log={:?}",
            writes.lock().unwrap(),
            app.ui.status,
            photocraft_ui_egui::shortcut_dispatch::take_log(&ctx)
        );
    }
    input.push(
        serde_json::from_str(r#"{"kind":"key","code":2035,"ctrl":true,"action":1}"#).unwrap(),
        1.,
        &mut events,
    );
    frame(&mut app, &mut events);
    eprintln!(
        "PROBE dispatch final: writes={:?} dirty={:?}",
        writes.lock().unwrap(),
        app.session.active().map(|s| s.is_dirty())
    );
}
#[cfg(any(feature = "host-recovery-test", error_probe_kittest_needs_eframe_host))]
#[test]
fn probe_kittest_driver_ctrl_s_in_host_workspace() {
    use egui_kittest::Harness;
    use photocraft_ui_egui::{PhotocraftApp, Services};
    use std::sync::{Arc, Mutex};
    let writes = Arc::new(Mutex::new(Vec::new()));
    let seen = writes.clone();
    let mut app = PhotocraftApp::new(
        photocraft_engine::Session::new(),
        Services {
            default_save: Some(Box::new(|_, _| Ok("/local/keyboard.psd".into()))),
            export: Some(Box::new(|_, _, _| Ok((vec![1], Vec::new())))),
            write: Some(Box::new(move |name, _| {
                seen.lock().unwrap().push(name.to_owned());
                Ok(())
            })),
            ..Default::default()
        },
    );
    app.run("file.new", serde_json::json!({"width": 16, "height": 16}))
        .unwrap();
    app.run("layer.new.layer", serde_json::json!({})).unwrap();
    // Replica of the upstream app_harness (shortcut_dispatch/tests.rs:82-87).
    let ctx = app.ctx().clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_context(ctx)
        .with_max_steps(64)
        .with_step_dt(1.0 / 60.0)
        .build_eframe(move |_cc| app);
    h.run_steps(8);
    // Replica of the upstream press() (tests.rs:122-132): physical_key None, run_steps(2).
    let m = egui::Modifiers {
        ctrl: true,
        ..Default::default()
    };
    h.input_mut().events.extend([
        egui::Event::ModifiersChanged(m),
        egui::Event::Key {
            key: egui::Key::S,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: m,
        },
        egui::Event::Key {
            key: egui::Key::S,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: m,
        },
        egui::Event::ModifiersChanged(egui::Modifiers::NONE),
    ]);
    h.run_steps(2);
    eprintln!(
        "PROBE kittest host-workspace Ctrl+S (physical_key None): writes={:?}",
        writes.lock().unwrap()
    );
    // Variant: same sequence but physical_key Some(S), as the host input path builds them.
    h.input_mut().events.extend([
        egui::Event::ModifiersChanged(m),
        egui::Event::Key {
            key: egui::Key::S,
            physical_key: Some(egui::Key::S),
            pressed: true,
            repeat: false,
            modifiers: m,
        },
        egui::Event::Key {
            key: egui::Key::S,
            physical_key: Some(egui::Key::S),
            pressed: false,
            repeat: false,
            modifiers: m,
        },
        egui::Event::ModifiersChanged(egui::Modifiers::NONE),
    ]);
    h.run_steps(2);
    eprintln!(
        "PROBE kittest host-workspace Ctrl+S (physical_key Some): writes={:?} total={}",
        writes.lock().unwrap(),
        writes.lock().unwrap().len()
    );
    // Control: plain 'e' through the same driver.
    h.state_mut().ui.tool = photocraft_ui_egui::state::Tool::Brush;
    h.input_mut().events.extend([egui::Event::Key {
        key: egui::Key::E,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    h.run_steps(2);
    eprintln!(
        "PROBE kittest host-workspace plain-e: tool={:?} writes_total={}",
        h.state_mut().ui.tool,
        writes.lock().unwrap().len()
    );
}
