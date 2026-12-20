//! The opening animation: the logo alone in the middle of the window, then
//! the app loads in under it as the logo leaves.
//!
//! One clock runs the whole thing. Both halves read their state off the same
//! 0–1 progress, so the logo and the app cannot drift apart.

use std::time::Duration;

use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, Div, ParentElement as _, Styled as _, div,
};

use super::ui::brand_splash;

/// Start to finish. The logo has the window to itself for the first half.
pub(super) const STARTUP: Duration = Duration::from_millis(900);
/// How far below its resting place the app starts, in px.
const RISE: f32 = 8.0;

/// The logo is fully in by here.
const LOGO_IN_END: f32 = 0.22;
/// The logo starts to leave here, and is gone by `LOGO_OUT_END`.
const LOGO_OUT_START: f32 = 0.5;
/// Progress by which the logo is fully gone.
const LOGO_OUT_END: f32 = 0.74;
/// The app starts to load in here, a beat after the logo starts to leave.
const APP_IN_START: f32 = 0.56;

/// The clock. Linear: each half shapes its own stretch of it.
pub(super) fn clock() -> Animation {
    Animation::new(STARTUP)
}

/// How far `t` is through the stretch from `start` to `end`, 0–1.
fn stretch(t: f32, start: f32, end: f32) -> f32 {
    ((t - start) / (end - start)).clamp(0.0, 1.0)
}

/// Fast at first, easing to a stop.
fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

/// Opacity of the logo at progress `t`.
fn logo_opacity(t: f32) -> f32 {
    ease_out(stretch(t, 0.0, LOGO_IN_END)) * (1.0 - stretch(t, LOGO_OUT_START, LOGO_OUT_END))
}

/// How far the app has loaded in at progress `t`, 0–1.
pub(super) fn app_arrival(t: f32) -> f32 {
    ease_out(stretch(t, APP_IN_START, 1.0))
}

/// Distance the page still sits below its resting place at progress `t`, in px.
pub(super) fn page_drop(t: f32) -> f32 {
    (1.0 - app_arrival(t)) * RISE
}

/// The logo, centred over the whole window. It takes no pointer events, so
/// the app under it is usable the moment it shows.
pub(super) fn splash() -> AnimationElement<Div> {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(brand_splash())
        .with_animation("startup-logo", clock(), |logo, t| {
            logo.opacity(logo_opacity(t))
        })
}

#[cfg(test)]
mod tests {
    use super::{APP_IN_START, LOGO_OUT_END, STARTUP, app_arrival, logo_opacity, page_drop};
    use std::time::Duration;

    #[test]
    fn the_whole_thing_takes_under_a_second() {
        assert!(STARTUP < Duration::from_secs(1));
    }

    #[test]
    fn the_logo_has_the_window_to_itself_first() {
        assert_eq!(logo_opacity(0.0), 0.0);
        for t in [0.25, 0.4, 0.5] {
            assert_eq!(logo_opacity(t), 1.0, "logo at {t}");
            assert_eq!(app_arrival(t), 0.0, "app at {t}");
        }
    }

    #[test]
    fn the_app_ends_fully_in_and_the_logo_fully_out() {
        assert_eq!(logo_opacity(LOGO_OUT_END), 0.0);
        assert_eq!(logo_opacity(1.0), 0.0);
        assert_eq!(app_arrival(1.0), 1.0);
        assert_eq!(page_drop(1.0), 0.0);
    }

    #[test]
    fn the_app_only_ever_comes_in() {
        let mut last = 0.0;
        for step in 0..=100 {
            let now = app_arrival(step as f32 / 100.0);
            assert!(now >= last);
            last = now;
        }
        assert!(app_arrival(APP_IN_START + 0.1) > 0.0);
    }
}
