//! The interface's zoom: its keys, the wheel, its row in Settings, and the window around it.

use super::support::*;
use crate::app::{App, Page, SettingsSection};
use crate::fixtures;
use crate::ui::theme::{MIN_WINDOW, STATUS_BAR, TOP_BAR};
use crate::ui::zoom::STEPS;
use cpui::Shortcut;
use cpui_test::{Harness, Role};
use std::time::Duration;

fn press(harness: &mut Harness<App>, keys: &str) -> cpui::FrameOutput {
    let output = harness.shortcut(Shortcut::parse(keys).unwrap());
    harness.frame();
    output
}

fn percent(harness: &Harness<App>) -> u16 {
    (harness.ctx.zoom() * 100.0).round() as u16
}

/// Where the widget keyed `key` is in the window's own pixels.
fn on_screen(harness: &mut Harness<App>, key: &str) -> cpui::Rect {
    let (rect, zoom) = (key_rect(harness, key), harness.ctx.zoom());
    cpui::Rect::new(rect.x * zoom, rect.y * zoom, rect.w * zoom, rect.h * zoom)
}

#[test]
fn the_keys_zoom_in_out_and_back() {
    let mut harness = harness_at(fixtures::home, (3200.0, 1900.0));
    for (keys, expected) in [
        ("mod-=", 110), ("mod-shift-=", 125), ("mod-+", 150), ("mod-shift-+", 175), ("mod--", 150), ("mod-0", 100),
        ("mod--", 90), ("mod--", 80), ("mod-0", 100),
    ] {
        press(&mut harness, keys);
        assert_eq!((percent(&harness), harness.app.settings.zoom), (expected, expected), "{keys}");
    }
    for _ in 0..20 {
        press(&mut harness, "mod-=");
    }
    assert_eq!(percent(&harness), 300);
    for _ in 0..20 {
        press(&mut harness, "mod--");
    }
    assert_eq!(percent(&harness), 50);
}

#[test]
fn zooming_types_nothing_into_a_field() {
    let mut harness = harness_at(fixtures::home, (2000.0, 1200.0));
    click_key(&mut harness, "url");
    harness.type_text("a-b=0");
    let before = harness.app.url.text.clone();
    for keys in ["mod-=", "mod--", "mod-0"] {
        press(&mut harness, keys);
    }
    assert!(before.ends_with("a-b=0"));
    assert_eq!(harness.app.url.text, before);
}

#[test]
fn everything_scales_by_exactly_the_zoom() {
    let mut harness = harness_at(fixtures::home, (3200.0, 1900.0));
    let normal = on_screen(&mut harness, "nav-library");
    for zoom in STEPS {
        harness.app.settings.zoom = zoom;
        harness.frame();
        let (rect, factor) = (on_screen(&mut harness, "nav-library"), f32::from(zoom) / 100.0);
        for (now, before) in [(rect.x, normal.x), (rect.y, normal.y), (rect.w, normal.w), (rect.h, normal.h)] {
            // Edges snap to whole pixels.
            assert!((now - before * factor).abs() <= factor.max(1.0) + 0.01, "{zoom}%: {rect:?} from {normal:?}");
        }
    }
}

#[test]
fn every_page_opens_and_fits_at_every_zoom() {
    for zoom in STEPS {
        let factor = f32::from(zoom.max(100)) / 100.0;
        let mut harness = harness_at(fixtures::settings, ((MIN_WINDOW.0 * factor).ceil(), (MIN_WINDOW.1 * factor).ceil()));
        harness.app.settings.zoom = zoom;
        harness.frame();
        assert_eq!(percent(&harness), zoom, "a window grown for it has room");
        let scale = f32::from(zoom) / 100.0;
        let (w, h) = ((MIN_WINDOW.0 * factor).ceil() / scale, (MIN_WINDOW.1 * factor).ceil() / scale);
        for (key, page) in [
            ("nav-downloads", Page::Downloads), ("nav-catalog", Page::Catalog), ("nav-library", Page::Library),
            ("nav-extensions", Page::Extensions), ("nav-verifier", Page::FlacChecker), ("nav-settings", Page::Settings),
        ] {
            click_key(&mut harness, key);
            assert_eq!(harness.app.page, page, "a click lands on {key} at {zoom}%");
            for (key, rect) in keys(&mut harness).iter().filter(|(key, _)| key.starts_with("nav-") || key == "sidebar-version") {
                assert!(rect.x >= 0.0 && rect.x + rect.w <= w + 0.5 && rect.y + rect.h <= h + 0.5, "{key} is cut off at {zoom}%: {rect:?}");
            }
        }
    }
}

#[test]
fn zooming_in_enlarges_a_window_that_is_too_small() {
    let mut harness = harness_at(fixtures::home, MIN_WINDOW);
    let asked = press(&mut harness, "mod-=").window_size.expect("the window grows");
    assert_eq!(asked, (1128.0, 661.0));
    assert_eq!(percent(&harness), 100, "nothing is squeezed before it has grown");
    harness.resize(asked.0, asked.1);
    harness.frame();
    assert_eq!(percent(&harness), 110);
    assert_eq!(press(&mut harness, "mod--").window_size, None, "zooming out leaves the window alone");
    assert_eq!(percent(&harness), 100);

    let mut harness = harness_at(fixtures::home, (2000.0, 1200.0));
    assert_eq!(press(&mut harness, "mod-=").window_size, None, "there is room already");
}

#[test]
fn a_window_made_smaller_shows_the_zoom_that_fits_and_goes_back() {
    let mut harness = harness_at(fixtures::settings, (1536.0, 900.0));
    harness.app.settings_section = SettingsSection::Appearance;
    harness.app.settings.zoom = 150;
    harness.frame();
    harness.frame();
    let limited = "Enlarge the window to zoom in further.";
    assert!(percent(&harness) == 150 && shows(&harness, "150%") && !shows(&harness, limited));
    harness.resize(1280.0, 750.0);
    harness.frame();
    harness.frame();
    assert_eq!((percent(&harness), harness.app.settings.zoom), (125, 150));
    assert!(shows(&harness, "125%") && shows(&harness, limited));
    harness.resize(1536.0, 900.0);
    harness.frame();
    assert_eq!(percent(&harness), 150);
}

#[test]
fn the_window_keeps_its_own_size_whatever_the_zoom() {
    let mut harness = harness_at(fixtures::home, (3072.0, 1800.0));
    for zoom in STEPS {
        harness.app.settings.zoom = zoom;
        for _ in 0..3 {
            harness.frame();
            assert_eq!(harness.app.shell.size, (3072.0, 1800.0), "{zoom}%");
        }
    }
}

#[test]
fn the_wheel_zooms_with_command_and_scrolls_without() {
    let mut harness = harness_at(fixtures::library_overflow, (1290.0, 760.0));
    let row = |harness: &mut Harness<App>| key_rect(harness, "entry-more-0").y;
    let (at, before) = ((700.0, 400.0), row(&mut harness));
    harness.hold_command(true);
    for (dy, expected) in [(-40.0, 110), (-40.0, 125), (40.0, 110), (40.0, 100), (40.0, 90), (-40.0, 100)] {
        harness.scroll_at(at, 0.0, dy);
        harness.advance(Duration::from_secs(1));
        assert_eq!(percent(&harness), expected);
    }
    // A trackpad goes in small steps.
    for _ in 0..5 {
        harness.scroll_at(at, 0.0, -4.0);
        harness.frame();
    }
    assert_eq!(percent(&harness), 100);
    for _ in 0..3 {
        harness.scroll_at(at, 0.0, -4.0);
        harness.frame();
    }
    assert_eq!(percent(&harness), 110);
    press(&mut harness, "mod-0");
    harness.hold_command(false);
    assert_eq!(row(&mut harness), before, "the page did not scroll");
    harness.scroll_at(at, 0.0, 120.0);
    harness.advance(Duration::from_secs(1));
    assert_eq!(percent(&harness), 100);
    assert!(!keys(&mut harness).iter().any(|(key, rect)| key == "entry-more-0" && rect.y == before), "the page scrolls");
}

#[test]
fn settings_have_buttons_for_it() {
    let mut harness = harness_at(fixtures::settings, (2000.0, 1200.0));
    harness.app.settings_section = SettingsSection::Appearance;
    harness.frame();
    harness.frame();
    click_key(&mut harness, "zoom-in");
    assert!(percent(&harness) == 110 && shows(&harness, "110%"));
    click_key(&mut harness, "zoom-out");
    click_key(&mut harness, "zoom-out");
    assert!(percent(&harness) == 90 && shows(&harness, "90%"));
    click_key(&mut harness, "reset-appearance");
    assert_eq!((percent(&harness), harness.app.settings.zoom), (100, 100));
    harness.app.settings.zoom = 50;
    harness.frame();
    assert!(!has_key(&mut harness, "zoom-out") && has_key(&mut harness, "zoom-in"), "the end is disabled");
}

#[test]
fn a_dialog_and_its_buttons_work_zoomed() {
    let mut harness = harness_at(fixtures::settings_reset_downloads, (1536.0, 900.0));
    harness.app.settings.zoom = 150;
    harness.advance(Duration::from_secs(1));
    let cancel = harness.get(Role::Button, "Cancel").rect();
    assert!(cancel.y > TOP_BAR && cancel.y + cancel.h < MIN_WINDOW.1 - STATUS_BAR && cancel.x + cancel.w < MIN_WINDOW.0, "{cancel:?}");
    harness.click(Role::Button, "Cancel");
    harness.advance(Duration::from_secs(1));
    assert!(harness.app.confirm_action.is_none());
}
