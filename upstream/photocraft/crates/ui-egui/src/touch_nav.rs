//! Two-or-more-finger canvas navigation.
//!
//! Fingers placed together on the canvas select pan and pinch-zoom until all fingers lift.
//! A second finger can promote an owned live stroke to navigation; the points received so far are
//! committed before the stroke is cut off. Pinch zoom and centroid pan themselves are applied by
//! the craft framework's canvas (egui's multi-touch state), not here.
//!
//! A grace after a lone Touch Start lets the first finger use its tool immediately while leaving a
//! window in which a staggered second finger can promote the gesture to navigation. The window
//! stays open while that first finger is stationary; moving it starts the short timeout. If
//! promotion happens, the flag [`PhotocraftApp::touch_nav_owned`] asks the paint tool's cancel to
//! commit the provisional stroke; if the first finger lifts first, its normal release commits it.
//!
//! This is the restored touch navigation state machine. The tree replacement of 2026-11-02 deleted
//! it together with the machinery the eframe-web backend needed; what the OHOS host still needs of
//! it is the grace/ownership core, which this file keeps. What was deliberately *not* restored, and
//! where those jobs live now:
//!
//! - `Origins`/`eligible` (both fingers must start on the canvas's unobstructed surface): origin
//!   filtering is the craft framework canvas's job now; a gesture that starts on a panel or dialog
//!   never acquires the canvas there.
//! - `normalize_pointer`/`PointerContacts`/`tools_suppressed`: the eframe-web backend's
//!   compatibility Primary press/release rewriting. The OHOS host does not go through that backend;
//!   its own input pipeline releases the primary contact when a second finger lands
//!   (`native/rust/src/input.rs`), and the framework then cancels the tool with the fallback
//!   `CancelReason::Blur`, which `touch_nav_owned` turns into the commit a staggered pinch owes.
//! - `pan_delta`: the craft framework canvas pans on its own multi-touch state.
//! - the `block_finger_input` one-finger-pan branch: the preference it read is gone with the old
//!   tree.

use egui::{Context, Event, Id, Pos2, TouchPhase};

use crate::PhotocraftApp;

/// Time to distinguish a staggered pinch from a single-finger tool, independent of frame rate.
const PINCH_GRACE_SECONDS: f64 = 0.05;
/// Ignore small contact jitter while deciding whether the first finger has moved.
const PINCH_GRACE_MOVE_THRESHOLD: f32 = 2.0;

#[derive(Clone, Copy, Default)]
struct Grace {
    /// The first contact's position while it is waiting for a possible second finger.
    origin: Option<Pos2>,
    /// The timeout starts only after the first contact leaves `origin`.
    started_at: Option<f64>,
    /// The first finger owns the tool until every contact is lifted.
    tool_owned: bool,
    /// One-shot fallback if the platform omitted the initial compatibility press.
    deferred_press: bool,
}

fn grace_id() -> Id {
    Id::new("pc-touch-pinch-grace")
}

fn with_grace(ctx: &Context, f: impl FnOnce(&mut Grace)) {
    ctx.data_mut(|d| {
        let mut g = d.get_temp::<Grace>(grace_id()).unwrap_or_default();
        f(&mut g);
        d.insert_temp(grace_id(), g);
    });
}

/// The first finger already owns this gesture, including while later fingers remain down.
pub fn tool_owned(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Grace>(grace_id()).is_some_and(|g| g.tool_owned))
}

/// Consume the one-shot deferred press armed when grace ends with a finger still down.
pub fn take_deferred_press(ctx: &Context) -> bool {
    let mut taken = false;
    with_grace(ctx, |g| {
        taken = g.deferred_press;
        g.deferred_press = false;
    });
    taken
}

/// Navigation is active this frame if it already was, or a second finger just landed. The lift
/// frame must still count as navigation so a pointer-up cannot commit the cancelled tool.
pub fn active_this_frame(was_nav: bool, touches: usize) -> bool {
    was_nav || touches >= 2
}

/// Stay in navigation while any finger is still down.
///
/// A leftover Primary after the last finger lifts must *not* keep the latch: that previously
/// delayed or swallowed a rapid second pinch/pan on touch screens.
pub fn next_latch(nav_this_frame: bool, touches: usize, pointer_down: bool) -> bool {
    let _ = pointer_down;
    touches >= 2 || (nav_this_frame && touches > 0)
}

/// How many fingers are down. egui keeps `active_touches` across frames until an End/Cancel, and
/// builds `MultiTouchInfo` (hence `multi_touch()`) only from two on, so a lone finger arrives
/// through the `any_touches()` fallback.
pub fn touch_count(ctx: &Context) -> usize {
    ctx.input(|i| i.multi_touch().map_or(usize::from(i.any_touches()), |m| m.num_touches))
}

fn clear_grace(ctx: &Context) {
    ctx.data_mut(|d| {
        d.remove::<Grace>(grace_id());
    });
}

/// Update the latch / grace and flag a promoted stroke for commit when navigating.
///
/// The first finger is allowed to start a tool during grace. A second finger in that window takes
/// over navigation and discards the provisional tool; after ownership, a later second finger flags
/// the live stroke ([`PhotocraftApp::touch_nav_owned`]), which the paint tool's cancel turns into a
/// real commit when the framework's Blur cancel arrives. The flag is sticky until the cancel
/// consumes it or the gesture ends: the host's primary release and the framework's cancel can land
/// in one frame or the next, and no stroke can start while two fingers navigate (the host keeps a
/// multi-touch frame away from the tool primary), so the flag cannot leak into another gesture.
/// Lifting while stationary commits the normal release.
pub fn update(app: &mut PhotocraftApp, ctx: &Context) -> bool {
    if app.stylus.is_pen() {
        app.touch_nav = false;
        app.touch_nav_owned = false;
        clear_grace(ctx);
        return false;
    }
    let touches = touch_count(ctx);
    let (pointer_down, now) = ctx.input(|i| (i.pointer.any_down(), i.time));
    let (lone_start, start_pos) = ctx.input(|i| {
        let start = i.events.iter().find_map(|event| match event {
            Event::Touch { phase: TouchPhase::Start, pos, .. } => Some(*pos),
            _ => None,
        });
        (touches == 1 && start.is_some(), start)
    });

    if touches == 0 && !pointer_down {
        // All contacts and the Primary are up — drop grace and any flag a promoted stroke left.
        // If Primary is still down but the platform omitted a touch snapshot this frame, keep
        // ticking so the fallback press works.
        app.touch_nav_owned = false;
        clear_grace(ctx);
    } else if lone_start && !app.touch_nav {
        with_grace(ctx, |g| {
            if !g.tool_owned && g.origin.is_none() {
                g.origin = start_pos;
            }
        });
    }

    // Keep the grace open while the first finger is still at its origin. Once it moves, start the
    // short timeout; an idle repaint is requested so the tool press is not lost.
    let origin = ctx.data(|d| d.get_temp::<Grace>(grace_id()).and_then(|g| g.origin));
    let first_moved = origin.is_some_and(|origin| {
        ctx.input(|i| {
            i.events.iter().any(|event| match event {
                Event::Touch { phase: TouchPhase::Move, pos, .. } => origin.distance(*pos) > PINCH_GRACE_MOVE_THRESHOLD,
                _ => false,
            })
        })
    });
    let mut remaining = None;
    with_grace(ctx, |g| {
        // Ownership is latched until lift. Stationary Move reports still differ from
        // the original contact: they must not rearm grace and replay a tool press.
        if !g.tool_owned && g.started_at.is_none() && first_moved {
            g.started_at = Some(now);
        }
        if let Some(started_at) = g.started_at {
            let elapsed = now - started_at;
            if (0.0..PINCH_GRACE_SECONDS).contains(&elapsed) {
                remaining = Some(PINCH_GRACE_SECONDS - elapsed);
            } else {
                g.started_at = None;
                g.tool_owned = true;
                g.deferred_press = pointer_down;
            }
        }
    });
    if let Some(remaining) = remaining {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
    }

    // A second contact always promotes the gesture to navigation. Before tool ownership this
    // discards the provisional stroke; after ownership it flags the live stroke for commit.
    let promote_to_nav = touches >= 2 && !app.touch_nav;
    if promote_to_nav && tool_owned(ctx) {
        app.touch_nav_owned = true;
    }
    // The promotion frame must not abort first: the commit runs when the paint tool's cancel
    // lands (this frame or the next), and it reads the app's live-stroke bookkeeping — clearing
    // it here would change what the commit finds.
    let committing = app.touch_nav_owned;
    let nav = app.touch_nav || active_this_frame(false, touches);
    if nav {
        if !committing {
            abort_tools(app);
        }
        clear_grace(ctx); // multi-touch owns the gesture; no deferred paint after
    }
    app.touch_nav = nav && next_latch(nav, touches, pointer_down);
    nav
}

/// Drop the in-progress paint bookkeeping without committing it. The tool's own stroke lives in
/// the craft framework's tool host and ends there (its cancel); this clears the app-level mirrors
/// so a navigation frame cannot leave a stale trail or preview.
fn abort_tools(app: &mut PhotocraftApp) {
    app.live_stroke = None;
    app.trail = None;
    app.move_preview = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(id: u64, phase: TouchPhase, x: f32) -> Event {
        Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(id), phase, pos: egui::pos2(x, 50.0), force: None }
    }

    #[test]
    fn a_held_contact_cannot_rearm_the_deferred_press() {
        let ctx = Context::default();
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), crate::Services::default());
        let mut frame = |time, events| {
            let mut deferred = false;
            ctx.run_ui(egui::RawInput { time: Some(time), events, ..Default::default() }, |ui| {
                assert!(!update(&mut app, ui.ctx()));
                deferred |= take_deferred_press(ui.ctx());
            })
            .textures_delta
            .clear();
            deferred
        };
        let pos = egui::pos2(100.0, 50.0);
        assert!(!frame(
            0.0,
            vec![
                touch(1, TouchPhase::Start, pos.x),
                Event::PointerMoved(pos),
                Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }
            ]
        ));
        assert!(!frame(0.01, vec![touch(1, TouchPhase::Move, 110.0)]));
        assert!(frame(0.07, vec![]), "grace must still provide its one fallback press");
        for n in 1..30 {
            assert!(!frame(0.07 + f64::from(n) * 0.04, vec![touch(1, TouchPhase::Move, 110.0)]), "a stationary report after ownership must not restart grace");
        }
    }

    #[test]
    fn a_second_finger_enters_navigation() {
        assert!(!active_this_frame(false, 0));
        assert!(!active_this_frame(false, 1));
        assert!(active_this_frame(false, 2));
        assert!(active_this_frame(false, 3));
        assert!(active_this_frame(true, 1));
        assert!(active_this_frame(true, 0), "the lift frame must still block the tool");
    }

    #[test]
    fn latch_holds_while_fingers_remain_not_on_leftover_primary() {
        assert!(next_latch(true, 2, true));
        assert!(next_latch(true, 1, true), "the remaining finger still navigates");
        assert!(!next_latch(true, 0, true), "leftover Primary alone must not keep the latch (blocks consecutive pinch)");
        assert!(!next_latch(true, 0, false));
        assert!(!next_latch(false, 1, true));
        assert!(next_latch(false, 2, true));
    }

    #[test]
    fn hostile_counts_never_enter_navigation_from_one_finger() {
        for n in [0, 1] {
            assert!(!active_this_frame(false, n));
            assert!(!next_latch(false, n, false));
        }
    }
}