//! Refresh queries once an action finished: SSE does not cover every key an action touches.
use crate::cx::Cx;

/// Call each frame after the button of action `id`; invalidates `prefixes` once when it succeeded.
pub fn on_done(cx: &mut Cx, id: &str, prefixes: &[&str]) {
    if cx.actions.take_result(id).is_some() {
        for p in prefixes {
            cx.store.invalidate(p);
        }
    }
}
