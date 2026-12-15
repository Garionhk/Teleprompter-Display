//! Drives the whole window: real clicks, keys and drawing.
//!
//! Set `TELEPROMPTER_SHOTS=<folder>` to also save pictures of the screen.

use std::path::PathBuf;

use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable as _};

use crate::app::TeleprompterApp;

type App = Harness<'static, TeleprompterApp>;

const SCRIPT_AREA: Pos2 = pos2(500.0, 200.0);

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("samples")
        .join(name)
}

fn window(file: Option<PathBuf>) -> App {
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 720.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            // eframe does this for the real app.
            let provider = egui_system_font_provider::SystemFontProvider::new();
            ctx.add_font_provider(std::sync::Arc::new(provider));
        })
        .wgpu()
        .build_eframe(|cc| TeleprompterApp::new(cc, file));
    h.run_steps(5);
    h
}

fn mouse_button(h: &App, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

fn click(h: &mut App, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    mouse_button(h, pos, true);
    h.step();
    mouse_button(h, pos, false);
    h.step();
}

fn press(h: &mut App, key: Key) {
    h.key_press(key);
    h.run_steps(2);
}

fn shot(h: &mut App, name: &str) -> image::RgbaImage {
    let picture = h.render().expect("draw");
    if let Some(folder) = std::env::var_os("TELEPROMPTER_SHOTS") {
        picture
            .save(PathBuf::from(folder).join(format!("{name}.png")))
            .expect("save picture");
    }
    picture
}

#[test]
fn each_click_moves_one_line() {
    let mut h = window(Some(sample("sample.srt")));
    let start = h.state().scroller.position();
    click(&mut h, SCRIPT_AREA);
    h.run_steps(60);
    let one = h.state().scroller.position() - start;
    assert!((one - 64.0 * 1.35).abs() < 2.0, "moved {one}");

    click(&mut h, SCRIPT_AREA);
    click(&mut h, SCRIPT_AREA);
    h.run_steps(60);
    let three = h.state().scroller.position() - start;
    assert!((three - 3.0 * one).abs() < 2.0, "moved {three}");
}

#[test]
fn clicking_the_bar_does_not_move_the_script() {
    let mut h = window(Some(sample("sample.txt")));
    let start = h.state().scroller.position();
    let button = h.get_by_label("Flip H").rect().center();
    click(&mut h, button);
    h.run_steps(60);
    assert!(h.state().settings.orientation.flip_h);
    assert_eq!(h.state().scroller.position(), start);
}

#[test]
fn space_starts_and_stops() {
    let mut h = window(Some(sample("sample.txt")));
    let start = h.state().scroller.position();
    press(&mut h, Key::Space);
    assert!(h.state().running);
    h.run_steps(180);
    let moved = h.state().scroller.position() - start;
    // 3 seconds at 20 lines per minute is one line.
    assert!((moved - 64.0 * 1.35).abs() < 4.0, "moved {moved}");

    click(&mut h, SCRIPT_AREA);
    assert!(h.state().running, "clicking keeps it scrolling");

    press(&mut h, Key::Space);
    assert!(!h.state().running);
    h.run_steps(60);
    let stopped = h.state().scroller.position();
    h.run_steps(60);
    assert_eq!(h.state().scroller.position(), stopped);
}

#[test]
fn space_works_after_using_a_button() {
    let mut h = window(Some(sample("sample.txt")));
    let button = h.get_by_label("Flip H").rect().center();
    click(&mut h, button);
    press(&mut h, Key::Space);
    assert!(h.state().running);
    assert!(h.state().settings.orientation.flip_h);
}

#[test]
fn stops_at_the_end_and_bar_hides_while_scrolling() {
    let mut h = window(Some(sample("sample.txt")));
    press(&mut h, Key::Space);
    h.run_steps(180);
    assert!(h.query_by_label("Open").is_none(), "bar is hidden");
    shot(&mut h, "scrolling");
    h.state_mut().settings.speed = 120.0;
    h.run_steps(60 * 40);
    assert!(!h.state().running);
    assert!(h.state().scroller.at_end());
    assert!(h.query_by_label("Open").is_some(), "bar is back");
    shot(&mut h, "end");
}

#[test]
fn shortcuts_change_settings() {
    let mut h = window(Some(sample("sample.txt")));
    let before = h.state().settings;
    press(&mut h, Key::Plus);
    press(&mut h, Key::Equals);
    assert!(h.state().settings.size > before.size * 1.2);
    press(&mut h, Key::Minus);
    press(&mut h, Key::Minus);
    assert!((h.state().settings.size - before.size).abs() < 0.01);
    press(&mut h, Key::ArrowRight);
    assert_eq!(h.state().settings.speed, before.speed + 2.0);
    press(&mut h, Key::ArrowLeft);
    press(&mut h, Key::H);
    press(&mut h, Key::V);
    press(&mut h, Key::R);
    let after = h.state().settings;
    assert_eq!(after.speed, before.speed);
    assert!(after.orientation.flip_h && after.orientation.flip_v);
    assert_eq!(after.orientation.turns, 1);
}

fn click_label(h: &mut App, label: &str) {
    let pos = h.get_by_label(label).rect().center();
    click(h, pos);
    h.run_steps(2);
}

#[test]
fn reset_buttons_only_reset_their_own_settings() {
    let mut h = window(Some(sample("sample.txt")));
    let default = h.state().settings;
    for key in [Key::Plus, Key::ArrowRight, Key::H, Key::V, Key::R] {
        press(&mut h, key);
    }
    let changed = h.state().settings;

    click_label(&mut h, "Reset size");
    assert_eq!(h.state().settings.size, default.size);
    assert_eq!(h.state().settings.orientation, changed.orientation);

    click_label(&mut h, "Reset orientation");
    assert_eq!(h.state().settings.orientation, default.orientation);
    assert_eq!(h.state().settings.speed, changed.speed);
}

#[derive(Default)]
struct TestStorage(std::collections::HashMap<String, String>);

impl eframe::Storage for TestStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

#[test]
fn next_launch_uses_the_settings_from_the_save_button() {
    let mut h = window(Some(sample("sample.txt")));
    for key in [Key::Plus, Key::ArrowRight, Key::H, Key::R] {
        press(&mut h, key);
    }
    shot(&mut h, "unsaved");
    click_label(&mut h, "Save settings");
    let saved = h.state().settings;
    assert!(h.query_by_label("Settings saved").is_some());

    // Changes after saving are for this session only.
    press(&mut h, Key::Plus);
    press(&mut h, Key::V);
    assert!(h.query_by_label("Save settings").is_some());

    let storage: &'static mut TestStorage = Box::leak(Box::default());
    eframe::App::save(h.state_mut(), storage);
    let storage: &'static TestStorage = storage;
    let next = Harness::builder().build_eframe(|cc| {
        cc.storage = Some(storage);
        TeleprompterApp::new(cc, None)
    });
    assert_eq!(next.state().settings, saved);
}

#[test]
fn draws_every_orientation() {
    let mut h = window(Some(sample("sample.txt")));
    let mut pictures = Vec::new();
    let mut sheet = image::RgbaImage::new(4 * 552, 4 * 362);
    for turns in 0..4u8 {
        for flips in 0..4u8 {
            let o = &mut h.state_mut().settings.orientation;
            o.turns = turns;
            o.flip_h = flips & 1 != 0;
            o.flip_v = flips & 2 != 0;
            h.run_steps(3);
            let picture = shot(
                &mut h,
                &format!("rotate{}_flips{flips}", u32::from(turns) * 90),
            );
            let small = image::imageops::thumbnail(&picture, 550, 360);
            image::imageops::replace(
                &mut sheet,
                &small,
                i64::from(flips) * 552,
                i64::from(turns) * 362,
            );
            pictures.push(picture);
        }
    }
    if let Some(folder) = std::env::var_os("TELEPROMPTER_SHOTS") {
        sheet.save(PathBuf::from(folder).join("sheet.png")).unwrap();
    }

    // Above the bar, a flipped picture is the exact mirror of the plain one.
    let mirrored = image::imageops::flip_horizontal(&pictures[0]);
    let lit = |p: &image::Rgba<u8>| p.0[0] > 128;
    let mut differing = 0;
    let mut lit_count = 0;
    for y in 0..600 {
        for x in 0..1100 {
            let (a, b) = (
                lit(mirrored.get_pixel(x, y)),
                lit(pictures[1].get_pixel(x, y)),
            );
            differing += usize::from(a != b);
            lit_count += usize::from(a);
        }
    }
    assert!(lit_count > 10_000, "text is drawn");
    assert!(differing < lit_count / 20, "{differing} of {lit_count}");
}

#[test]
fn sideways_text_stays_clear_of_the_bar() {
    let mut h = window(Some(sample("sample.txt")));
    h.state_mut().settings.orientation.turns = 1;
    press(&mut h, Key::Space);
    h.run_steps(180);
    assert!(h.query_by_label("Open").is_none(), "bar is hidden");
    let picture = shot(&mut h, "sideways_scrolling");
    let bar_area = picture.enumerate_pixels().filter(|(_, y, _)| *y > 650);
    assert!(bar_area.into_iter().all(|(_, _, p)| p.0[0] < 40));
}

#[test]
fn draws_each_file_type_and_the_welcome_screen() {
    shot(&mut window(None), "welcome");
    shot(&mut window(Some(sample("sample.md"))), "markdown");
    shot(&mut window(Some(sample("sample.srt"))), "subtitles");
    let mut h = window(Some(sample("nothing.txt")));
    assert!(h.query_by_label_contains("Could not read").is_some());
    shot(&mut h, "error");
}

#[test]
fn many_different_characters_at_the_largest_size() {
    // 3000 different Chinese characters would overflow the font texture.
    let text: String = (0x4e00..0x4e00 + 3000).filter_map(char::from_u32).collect();
    let file = std::env::temp_dir().join(format!("teleprompter_{}.txt", std::process::id()));
    std::fs::write(&file, text).unwrap();
    let mut h = window(Some(file.clone()));
    std::fs::remove_file(file).unwrap();
    for size in [300.0, 120.0, 250.0] {
        h.state_mut().settings.size = size;
        h.run_steps(4);
        let fill = h.ctx.fonts(|f| f.font_atlas_fill_ratio());
        assert!(fill < 1.0, "font texture overflowed at size {size}");
    }
    shot(&mut h, "many_characters");
}
