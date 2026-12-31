//! Forward authorized in-memory drops to the editor's existing open/place routing.
//!
//! 0.24.1 removed the old `open_dropped` / `drop_target` surface. The engine exposes
//! `PhotocraftApp::dropped_on_canvas(&mut self, ctx, names) -> (Vec<bool>,
//! Option<CanvasDropTarget>)` (v0.25.0): it resolves the drop point through
//! `services.cursor_pos`, routes each file to the document the canvas shows (placing a layer,
//! committing the transform when the transform tool was active) or to "open a document", and
//! reports per-file whether it was placed plus where a placed drop lands (a plain Canvas target
//! stays None; a Frame/Artboard target rides along as Some). The worker classifies the flags into
//! the engine's own inboxes: placed files go to `place_inbox` (the engine's queue_web_places
//! path wraps a Some target into `DropPlace::At`), open targets to `inbox` (the engine's
//! open_bytes path), both drained on the next frame.
use photocraft_ui_egui::PhotocraftApp;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// The drop point the engine's `cursor_pos` service resolves, in egui points. Set right before
/// `dropped_on_canvas` runs and consumed by the closure (take-once; a second call falls back to
/// the last pointer position, which is never worse than "no drop").
#[derive(Default)]
pub struct DropPos(Arc<Mutex<Option<egui::Pos2>>>);

impl DropPos {
    pub fn new() -> Self {
        Self::default()
    }

    fn set(&self, at: egui::Pos2) {
        if let Ok(mut guard) = self.0.lock() {
            *guard = Some(at);
        }
    }

    fn take(&self) -> Option<egui::Pos2> {
        self.0.lock().ok().and_then(|mut guard| guard.take())
    }

    /// The `services.cursor_pos` closure: the engine calls it inside `dropped_on_canvas`
    /// (file_open.rs cursor_pos → services.cursor_pos), on the same worker thread.
    pub fn service(&self) -> Box<dyn FnMut(&egui::Context) -> Option<egui::Pos2>> {
        let slot = Arc::clone(&self.0);
        Box::new(move |ctx: &egui::Context| {
            if let Ok(mut guard) = slot.lock() {
                guard.take().or_else(|| {
                    ctx.input(|i| i.pointer.latest_pos())
                })
            } else {
                ctx.input(|i| i.pointer.latest_pos())
            }
        })
    }
}

fn point(ctx: &egui::Context, x: f32, y: f32) -> Result<egui::Pos2, String> {
    let scale = ctx.pixels_per_point();
    if !x.is_finite() || !y.is_finite() || !scale.is_finite() || scale <= 0. {
        return Err("Invalid image drop position".into());
    }
    let point = egui::pos2(x / scale, y / scale);
    if !point.x.is_finite() || !point.y.is_finite() {
        return Err("Image drop position exceeds coordinate range".into());
    }
    Ok(point)
}

/// Feedback and the final action use the same geometry: the canvas rect the editor last drew.
/// `dropped_on_canvas` is deliberately not called here — it has side effects (it commits the
/// transform tool), so the hover preview uses the rect only.
pub fn feedback(
    app: &PhotocraftApp,
    ctx: &egui::Context,
    x: f32,
    y: f32,
    sequence: i32,
) -> Result<String, String> {
    let at = point(ctx, x, y)?;
    // 0.24.1: the engine routes a drop to the canvas only when a document is open AND the point
    // is inside the canvas rect (file_open.rs `target_at`: `has_document && canvas.contains(p)`).
    // `last_canvas_rect` keeps its 800x600 default even with no document, so the has_document
    // check is what makes "no document" previews report "open" rather than "place".
    let place = app.session.active().is_some() && app.last_canvas_rect.contains(at);
    let rect = app.last_canvas_rect;
    let scale = ctx.pixels_per_point();
    Ok(serde_json::json!({
        "sequence": sequence,
        "mode": if place { "place" } else { "open" },
        "left": rect.left() * scale,
        "top": rect.top() * scale,
        "width": rect.width() * scale,
        "height": rect.height() * scale,
    })
    .to_string())
}

pub fn receive(
    app: &mut PhotocraftApp,
    ctx: &egui::Context,
    drop_pos: &DropPos,
    name: String,
    data: Vec<u8>,
    x: f32,
    y: f32,
) -> Result<(), String> {
    let at = point(ctx, x, y)?;
    if data.is_empty() {
        return Err("Dropped image is empty".into());
    }
    // Never expose an absolute or temporary path: the editor must read the authorized bytes.
    let name = std::path::Path::new(&name)
        .file_name()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dropped-image"));
    let name = name.to_string_lossy().into_owned();
    drop_pos.set(at);
    // The engine decides where each file goes; it drains both inboxes on the next frame.
    // v0.25.0: the call also reports where a placed drop lands (plain Canvas -> None,
    // Frame/Artboard -> Some); the engine's queue_web_places wraps a Some target itself.
    let (placed_flags, drop_target) = app.dropped_on_canvas(ctx, &[name.clone()]);
    let placed = placed_flags.first().copied().unwrap_or(false);
    if placed {
        // A place needs the document the drop belongs to; without an active document the
        // engine itself reports no place, so the inbox stays empty and the drop is dropped.
        let doc_id = app.session.active().map(|state| state.doc.id);
        if let (Some(doc_id), Some(inbox)) =
            (doc_id, app.services.place_inbox.as_ref())
        {
            if let Ok(mut inbox) = inbox.lock() {
                // v0.25.0: the inbox element is a 4-tuple; the drop target rides along so a
                // Frame/Artboard drop keeps its destination through the engine's queue.
                inbox.push((doc_id, name, data, drop_target));
            }
        }
    } else if let Some(inbox) = app.services.inbox.as_ref() {
        if let Ok(mut inbox) = inbox.lock() {
            inbox.push((name, data));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/drop_import.rs"]
mod tests;