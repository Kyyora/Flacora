//! The interface's zoom, in percent of its normal size. CPUI scales what it draws and the pointer
//! alike, so a zoomed window has fewer logical pixels for the layout. The layout needs
//! [`MIN_WINDOW`] of them: zooming in enlarges the window when it has to, and a window too small
//! for the chosen zoom shows the largest one that fits, never less than 100%.

use super::theme::MIN_WINDOW;
use crate::app::App;
use cpui::{Rect, Response, Ui};

/// The percentages zooming goes through.
pub const STEPS: [u16; 13] = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];
pub const DEFAULT: u16 = 100;
pub const LEAST: u16 = STEPS[0];
pub const MOST: u16 = STEPS[STEPS.len() - 1];
/// How far a pinch or the wheel goes for one step, as the logarithm of its factor. A wheel notch
/// is about 0.2.
const PINCH_STEP: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    In,
    Out,
    Reset,
}

/// Applies the chosen zoom as far as the window has room for it. Returns the window's size in the
/// system's logical pixels, which the zoom does not change. Runs before anything else is built.
pub fn apply(s: &mut App, ui: &mut Ui<'_>) -> (f32, f32) {
    let (zoom, (w, h)) = (ui.zoom(), ui.window_size());
    // Multiplying the zoom back in leaves a rounding error, which must not look like a resize.
    let whole = |v: f32| (v * zoom * 100.0).round() / 100.0;
    let size = (whole(w), whole(h));
    // A minimized window reports no size.
    if size.0 >= 1.0 && size.1 >= 1.0 {
        s.shell.size = size;
        let factor = f32::from(s.settings.zoom.min(fits(size))) / 100.0;
        if factor != zoom {
            ui.set_zoom(factor);
        }
    }
    size
}

/// The zoom shown, which is less than the chosen one in a window too small for it.
pub fn shown(ui: &Ui<'_>) -> u16 {
    (ui.zoom() * 100.0).round() as u16
}

/// The largest zoom that leaves the layout its smallest size in a window of `size`.
fn fits(size: (f32, f32)) -> u16 {
    let percent = (size.0 / MIN_WINDOW.0).min(size.1 / MIN_WINDOW.1) * 100.0;
    percent.floor().clamp(f32::from(DEFAULT), f32::from(MOST)) as u16
}

/// The largest zoom the window can be given room for: on its screen, or as it is if maximized.
fn most(s: &App, ui: &Ui<'_>) -> u16 {
    let now = fits(s.shell.size);
    if ui.window_maximized() {
        return now;
    }
    ui.window_monitor().map_or(MOST, |monitor| now.max(fits((monitor.work_area.w, monitor.work_area.h))))
}

fn next(from: u16, change: Change, most: u16) -> Option<u16> {
    match change {
        Change::In => STEPS.into_iter().find(|step| *step > from && *step <= most),
        Change::Out => STEPS.into_iter().rev().find(|step| *step < from),
        Change::Reset => Some(DEFAULT),
    }
}

/// Whether there is a step left for `change`.
pub fn can(s: &App, ui: &Ui<'_>, change: Change) -> bool {
    next(shown(ui), change, most(s, ui)).is_some()
}

pub fn change(s: &mut App, ui: &mut Ui<'_>, change: Change) {
    let Some(zoom) = next(shown(ui), change, most(s, ui)) else { return };
    s.set_zoom(zoom);
    if ui.window_maximized() {
        return;
    }
    let Some(size) = room_for(zoom, s.shell.size) else { return };
    ui.set_window_size(size.0, size.1);
    if let (Some(at), Some(monitor)) = (ui.window_position(), ui.window_monitor()) {
        let to = kept_on(monitor.work_area, at, size);
        if to != at {
            ui.set_window_position(to.0, to.1);
        }
    }
}

/// The size a window of `size` has to grow to for `zoom`, if it is too small.
fn room_for(zoom: u16, size: (f32, f32)) -> Option<(f32, f32)> {
    if fits(size) >= zoom.max(DEFAULT) {
        return None;
    }
    // One pixel more, as the system rounds to physical pixels.
    let needed = |least: f32, now: f32| ((least * f32::from(zoom) / 100.0).ceil() + 1.0).max(now);
    Some((needed(MIN_WINDOW.0, size.0), needed(MIN_WINDOW.1, size.1)))
}

/// Where a window at `at` goes so that `size` ends inside `area`; it moves only left and up.
fn kept_on(area: Rect, at: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    let along = |at: f32, size: f32, start: f32, length: f32| at.min((start + length - size).max(start));
    (along(at.0, size.0, area.x, area.w), along(at.1, size.1, area.y, area.h))
}

/// Zooms with a trackpad pinch, or Command (Control outside macOS) and the wheel, over `window`.
pub fn pinch(s: &mut App, ui: &mut Ui<'_>, window: &Response) {
    let Some(pinch) = ui.pinch_on(window) else { return };
    let moved = pinch.factor.ln();
    if !moved.is_finite() {
        return;
    }
    // Turning around starts over.
    let gone = if s.shell.pinched * moved < 0.0 { moved } else { s.shell.pinched + moved };
    if gone.abs() < PINCH_STEP {
        s.shell.pinched = gone;
        return;
    }
    s.shell.pinched = 0.0;
    change(s, ui, if gone > 0.0 { Change::In } else { Change::Out });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_up_and_back_down_through_the_same_percentages() {
        let mut up = vec![LEAST];
        while let Some(step) = next(up[up.len() - 1], Change::In, MOST) {
            up.push(step);
        }
        assert_eq!(up, STEPS);
        let mut down = vec![MOST];
        while let Some(step) = next(down[down.len() - 1], Change::Out, MOST) {
            down.push(step);
        }
        down.reverse();
        assert_eq!(down, STEPS);
        assert_eq!(next(137, Change::In, MOST), Some(150), "from a zoom the window cut short");
        assert_eq!(next(137, Change::Out, MOST), Some(125));
        assert_eq!(next(150, Change::In, 173), None, "the screen has no room for more");
    }

    #[test]
    fn a_window_grown_for_a_zoom_fits_it_at_every_display_scale() {
        for zoom in STEPS.into_iter().filter(|zoom| *zoom > DEFAULT) {
            let (w, h) = room_for(zoom, MIN_WINDOW).unwrap();
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
                let physical = |v: f32| (v * scale).floor() / scale;
                assert!(fits((physical(w), physical(h))) >= zoom, "{zoom}% at {scale}");
            }
            assert_eq!(room_for(zoom, (w, h)), None);
        }
        assert_eq!(room_for(LEAST, MIN_WINDOW), None);
        assert_eq!(room_for(150, (1200.0, 1000.0)), Some((1537.0, 1000.0)), "a side with room stays");
    }

    #[test]
    fn a_grown_window_stays_on_its_screen() {
        let area = Rect::new(0.0, 0.0, 1920.0, 1040.0);
        assert_eq!(kept_on(area, (100.0, 50.0), (1537.0, 901.0)), (100.0, 50.0));
        assert_eq!(kept_on(area, (800.0, 400.0), (1537.0, 901.0)), (383.0, 139.0));
        let left = Rect::new(-1920.0, 0.0, 1920.0, 1040.0);
        assert_eq!(kept_on(left, (-900.0, 0.0), (1537.0, 901.0)), (-1537.0, 0.0));
    }
}
