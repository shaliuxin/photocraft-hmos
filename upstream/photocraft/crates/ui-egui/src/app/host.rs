//! The frame a host that is not eframe drives.
//!
//! On the desktop eframe owns the window: its event loop delivers the input, and each pass is
//! handed an `eframe::Frame` carrying the window and its timings. A platform shell that owns the
//! window itself — HarmonyOS' ArkUI/XComponent, a scripted host — drives the same three stages
//! directly and passes no frame at all: [`file_dialog::ParentFrame`] is `()` there.
//!
//! One frame, in the window's order: [`PhotocraftApp::host_input`], then
//! [`PhotocraftApp::host_logic`], then [`PhotocraftApp::host_ui`]. Keep `host_ui` last, and call
//! it exactly once per frame that ran `host_input`: it closes the frame's stage record.

use super::{PhotocraftApp, gpu_canvas, native_menu, shortcuts, stylus};

impl PhotocraftApp {
    /// Input: the events the host collected since the previous frame, adjusted in place.
    ///
    /// The adjustments the desktop's `raw_input_hook` runs, in the same order, so a shell without
    /// eframe hands the widgets exactly what the eframe host would: the framework's pre-input
    /// pass, the installed-font and tablet drains, the caption fix, the native menu, the
    /// clipboard keys, the stale-input withdrawal and the pen contacts.
    pub fn host_input(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let frame_start = gpu_canvas::now_ms();
        let brush_repeats = crate::shortcut_dispatch::brush_shortcut_repeats(self, raw_input);
        self.framework_before_input_with_repeat(ctx, brush_repeats);
        #[cfg(not(target_arch = "wasm32"))]
        crate::text::installed_fonts::on_input(raw_input);
        if let Some(tablet_poll) = self.services.tablet_poll.as_mut() {
            tablet_poll(ctx, raw_input);
        }
        // An undecorated window gets its caption back when the toolkit changes its flags
        // (maximize, restore, …): take it off again before the frame is laid out (#2246).
        if let Some(window_frame) = self.services.window_frame.as_mut() {
            window_frame();
        }
        // Native menu clicks become the commands they fire (see `native_menu`).
        native_menu::poll(self, ctx);
        // A paste the performance report held back must not come back with its key's release
        // (same gate the desktop's `raw_input_hook` runs); v0.25.0 gave `clipboard_keys` its
        // fourth argument, the text reader the type-edit paste consults (#18254).
        if !shortcuts::measuring(self) {
            shortcuts::clipboard_keys(ctx, ctx.text_edit_focused() || self.ui.text_edit.is_some(), raw_input, &mut shortcuts::services_text_reader(&mut self.services));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.withdraw_stale_input(ctx);
        // A pen held still is no touch screen's press-and-hold right click (stylus.rs).
        let pen_down = self.stylus.pen_contacts.observe(&raw_input.events);
        stylus::pen_hold_is_no_right_click(ctx, pen_down);
        // The OS's moves.
        let moves = raw_input.events.iter().filter(|e| matches!(e, egui::Event::PointerMoved(_))).count();
        self.perf.stage.start(frame_start, moves);
    }

    /// Logic: the frame's work before anything is drawn (commands, jobs, documents, prefs).
    pub fn host_logic(&mut self, ctx: &egui::Context) {
        self.logic_frame(ctx, None);
    }

    /// The UI pass: draw the editor into a full-window `Ui` and close the frame's stage record.
    pub fn host_ui(&mut self, ui: &mut egui::Ui) {
        self.ui_frame(ui, None);
    }

    /// Closing the window: the body the desktop's `on_exit` runs — save what the app remembers
    /// across runs, close the control channel, and fire the host's exit hook. A host calls this
    /// once, after its last frame.
    pub fn host_exit(&mut self) {
        if let Err(err) = super::tool_memory::save_on_exit(self) {
            log::warn!("Preferences: could not save the final tool state: {err}");
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.close_control();
        if let Some(at_exit) = self.services.at_exit.take() {
            at_exit();
        }
    }
}