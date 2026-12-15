//! The window: script display, control bar, mouse and keyboard.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align2, Color32, Event, FontId, Key, Mesh, Pos2, Rect, RichText, Sense, Shape, Stroke,
    TextFormat, ViewportCommand, pos2, text::LayoutJob, vec2,
};
use serde::{Deserialize, Serialize};

use crate::orientation::Orientation;
use crate::script::{EXTENSIONS, Script};
use crate::scroller::{Line, Scroller};

const TEXT_COLOR: Color32 = Color32::WHITE;
const BOLD_COLOR: Color32 = Color32::from_rgb(255, 214, 80);
const ACCENT: Color32 = Color32::from_rgb(40, 120, 220);

const MIN_SIZE: f32 = 20.0;
const MAX_SIZE: f32 = 300.0;
const ZOOM_STEP: f32 = 1.1;

/// Auto-scroll speed, in lines per minute.
const MIN_SPEED: f32 = 2.0;
const MAX_SPEED: f32 = 120.0;
const SPEED_STEP: f32 = 2.0;

const LINE_SPACING: f32 = 1.35;
/// How far down the page the line being read sits.
const READING_LINE: f32 = 0.35;
/// Seconds without mouse movement before the bar hides while scrolling.
const HIDE_AFTER: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: f32,
    pub speed: f32,
    pub orientation: Orientation,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            size: 64.0,
            speed: 20.0,
            orientation: Orientation::default(),
        }
    }
}

struct Document {
    name: String,
    script: Script,
    /// Texture space needed by all the script's letters at font size 1.
    glyph_area: f32,
}

pub struct TeleprompterApp {
    pub settings: Settings,
    /// What the next launch starts with; only changed by "Save settings".
    saved: Settings,
    pub running: bool,
    pub scroller: Scroller,
    document: Option<Document>,
    error: Option<String>,
    last_mouse_move: f64,
    bar_rect: Rect,
    bar_height: f32,
    want_open_dialog: bool,
    want_save: bool,
}

impl TeleprompterApp {
    pub fn new(cc: &eframe::CreationContext<'_>, file: Option<PathBuf>) -> Self {
        setup_style(&cc.egui_ctx);

        let mut settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        settings.size = settings.size.clamp(MIN_SIZE, MAX_SIZE);
        settings.speed = settings.speed.clamp(MIN_SPEED, MAX_SPEED);

        let mut app = Self {
            settings,
            saved: settings,
            running: false,
            scroller: Scroller::default(),
            document: None,
            error: None,
            last_mouse_move: 0.0,
            bar_rect: Rect::NOTHING,
            bar_height: 0.0,
            want_open_dialog: false,
            want_save: false,
        };
        if let Some(file) = file {
            app.open(&cc.egui_ctx, &file);
        }
        app
    }

    fn open(&mut self, ctx: &egui::Context, path: &Path) {
        self.running = false;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match Script::load(path) {
            Ok(script) => {
                ctx.send_viewport_cmd(ViewportCommand::Title(format!("{name} – Teleprompter")));
                self.document = Some(Document {
                    name,
                    glyph_area: glyph_area(&script),
                    script,
                });
                self.scroller.reset();
                self.error = None;
            }
            Err(error) => self.error = Some(format!("{name}: {error}")),
        }
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        self.running = false;
        let file = rfd::FileDialog::new()
            .set_title("Open script")
            .add_filter("Scripts (txt, srt, md)", &EXTENSIONS)
            .pick_file();
        if let Some(file) = file {
            self.open(ctx, &file);
        }
    }

    fn toggle_running(&mut self) {
        if self.running {
            self.running = false;
        } else if self.document.is_some() {
            if self.scroller.at_end() {
                self.scroller.jump_to_start();
            }
            self.running = true;
        }
    }

    fn zoom(&mut self, factor: f32) {
        self.settings.size = (self.settings.size * factor).clamp(MIN_SIZE, MAX_SIZE);
    }

    fn change_speed(&mut self, change: f32) {
        self.settings.speed = (self.settings.speed + change).clamp(MIN_SPEED, MAX_SPEED);
    }

    /// Handle shortcuts, removing them so that buttons do not react as well.
    fn handle_keys(&mut self, ctx: &egui::Context) {
        let mut keys = Vec::new();
        ctx.input_mut(|i| {
            i.events.retain(|event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    let zoom = matches!(key, Key::Plus | Key::Equals | Key::Minus);
                    let plain = !modifiers.command && !modifiers.ctrl && !modifiers.alt;
                    let ours = plain || (modifiers.command && (zoom || *key == Key::O));
                    if ours {
                        keys.push((*key, *repeat));
                    }
                    !ours
                }
                _ => true,
            });
        });

        for (key, repeat) in keys {
            match key {
                // These work while the key is held down.
                Key::Plus | Key::Equals => self.zoom(ZOOM_STEP),
                Key::Minus => self.zoom(1.0 / ZOOM_STEP),
                Key::ArrowDown => self.scroller.step(true),
                Key::ArrowUp => self.scroller.step(false),
                Key::ArrowRight => self.change_speed(SPEED_STEP),
                Key::ArrowLeft => self.change_speed(-SPEED_STEP),
                _ if repeat => {}
                Key::Space => self.toggle_running(),
                Key::H => self.settings.orientation.flip_h ^= true,
                Key::V => self.settings.orientation.flip_v ^= true,
                Key::R => self.settings.orientation.rotate(),
                Key::F => toggle_fullscreen(ctx),
                Key::Escape => ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false)),
                Key::Home => self.scroller.jump_to_start(),
                Key::O => self.want_open_dialog = true,
                _ => {}
            }
        }
    }

    fn bar_visible(&self, ctx: &egui::Context) -> bool {
        let over_bar = ctx.input(|i| {
            i.pointer
                .hover_pos()
                .is_some_and(|p| self.bar_rect.contains(p))
        });
        let idle = ctx.input(|i| i.time) - self.last_mouse_move;
        !self.running || over_bar || ctx.egui_is_using_pointer() || idle < HIDE_AFTER
    }

    fn control_bar(&mut self, ctx: &egui::Context) {
        let width = ctx.content_rect().width();
        let area = egui::Area::new(egui::Id::unique("control_bar"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, 0.0])
            .constrain(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(32, 33, 36))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(width - 24.0);
                        if let Some(error) = &self.error {
                            ui.colored_label(Color32::from_rgb(255, 120, 110), error);
                        }
                        ui.horizontal_wrapped(|ui| self.controls(ui));
                        ui.horizontal(|ui| self.status_row(ui));
                    });
            });
        self.bar_rect = area.response.rect;
        self.bar_height = self.bar_rect.height();
    }

    fn status_row(&mut self, ui: &mut egui::Ui) {
        let buttons = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(buttons, |ui| {
            if ui.button("Fullscreen").on_hover_text("F").clicked() {
                toggle_fullscreen(ui.ctx());
            }
            let changed = self.settings != self.saved;
            let label = if changed {
                "Save settings"
            } else {
                "Settings saved"
            };
            if ui
                .add_enabled(changed, egui::Button::new(label))
                .on_hover_text("Start with this size, speed, flip and rotation next time")
                .clicked()
            {
                self.want_save = true;
            }
            if let Some(document) = &self.document {
                let percent = (self.scroller.progress() * 100.0).round();
                let text = RichText::new(format!("{}  ·  {percent}%", document.name))
                    .size(12.0)
                    .color(Color32::from_gray(150));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(text).truncate());
                });
            }
        });
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        if ui.button("Open").on_hover_text("O").clicked() {
            self.want_open_dialog = true;
        }

        let label = if self.running { "Stop" } else { "Start" };
        let start = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(ACCENT)
            .min_size(vec2(64.0, 0.0));
        if ui
            .add_enabled(self.document.is_some(), start)
            .on_hover_text("Space")
            .clicked()
        {
            self.toggle_running();
        }

        ui.separator();
        ui.label("Speed");
        ui.add(
            egui::Slider::new(&mut self.settings.speed, MIN_SPEED..=MAX_SPEED)
                .logarithmic(true)
                .step_by(1.0)
                .show_value(false),
        )
        .on_hover_text("Left / Right arrow");
        ui.add_sized(
            [84.0, 20.0],
            egui::Label::new(format!("{:.0} lines/min", self.settings.speed)).extend(),
        );

        ui.separator();
        if ui.button("A−").on_hover_text("Smaller text: −").clicked() {
            self.zoom(1.0 / ZOOM_STEP);
        }
        if ui.button("A+").on_hover_text("Larger text: +").clicked() {
            self.zoom(ZOOM_STEP);
        }
        if ui
            .button("Reset size")
            .on_hover_text("Back to the normal text size")
            .clicked()
        {
            self.settings.size = Settings::default().size;
        }

        ui.separator();
        let orientation = &mut self.settings.orientation;
        ui.toggle_value(&mut orientation.flip_h, "Flip H")
            .on_hover_text("Mirror left to right: H");
        ui.toggle_value(&mut orientation.flip_v, "Flip V")
            .on_hover_text("Mirror top to bottom: V");

        ui.separator();
        for turns in 0..4 {
            ui.selectable_value(
                &mut orientation.turns,
                turns,
                format!("{}°", u32::from(turns) * 90),
            )
            .on_hover_text("Rotate. Next rotation: R");
        }
        if ui
            .button("Reset orientation")
            .on_hover_text("No flip, no rotation")
            .clicked()
        {
            *orientation = Orientation::default();
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui, screen: Rect) {
        let area = Rect::from_center_size(screen.center(), vec2(screen.width(), 160.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.vertical_centered(|ui| {
                let open = egui::Button::new(
                    RichText::new("Open a script")
                        .size(26.0)
                        .color(Color32::WHITE),
                )
                .fill(ACCENT)
                .min_size(vec2(240.0, 60.0));
                if ui.add(open).clicked() {
                    self.want_open_dialog = true;
                }
                ui.add_space(14.0);
                ui.label(
                    RichText::new("or drop a .txt, .srt or .md file here")
                        .size(18.0)
                        .color(Color32::from_gray(170)),
                );
            });
        });
    }

    fn script_view(&mut self, ui: &mut egui::Ui, screen: Rect) {
        let ctx = ui.ctx().clone();
        let response = ui.interact(screen, ui.scope_id().with("script"), Sense::click());
        if response.contains_pointer() {
            // React to the press itself, so that no click is missed.
            let (presses, wheel) = ctx.input(|i| {
                let presses = i.events.iter().filter(|e| {
                    matches!(
                        e,
                        Event::PointerButton {
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            ..
                        }
                    )
                });
                (presses.count(), i.smooth_scroll_delta().y)
            });
            for _ in 0..presses {
                self.scroller.step(true);
            }
            if wheel != 0.0 {
                self.scroller.scroll_by(-wheel);
            }
        }

        let Some(document) = &self.document else {
            return;
        };
        let orientation = self.settings.orientation;
        let mut screen = screen;
        if orientation.is_sideways() {
            // Lines run up and down, so the bar would cover one end of them.
            // Keep its space free even when hidden, so the text never rewraps.
            screen.max.y -= self.bar_height;
        }
        let page = orientation.page_size(screen);
        let margin = page.x * 0.07;
        let size = self.settings.size;

        // Very large text in a script with thousands of different characters
        // does not fit in the font texture, so draw it smaller and enlarge it.
        let pixels_per_point = ctx.pixels_per_point();
        let texture_side = ctx.input(|i| i.max_texture_side) as f32;
        let largest =
            (0.3 * texture_side.powi(2) / document.glyph_area.max(1.0)).sqrt() / pixels_per_point;
        let font_size = size.min(largest.max(8.0));
        let enlarge = size / font_size;

        let job = layout_job(
            &document.script,
            font_size,
            (page.x - 2.0 * margin) / enlarge,
        );
        let galley = ctx.fonts_mut(|f| f.layout_job(job));

        let mut first_char = 0;
        let lines = galley
            .rows
            .iter()
            .map(|row| {
                let line = Line {
                    first_char,
                    top: row.pos.y * enlarge,
                    height: row.row.size.y * enlarge,
                    blank: row.row.glyphs.iter().all(|g| g.chr.is_whitespace()),
                };
                first_char += row.char_count_including_newline().0;
                line
            })
            .collect();
        self.scroller.set_lines(lines);

        let speed = if self.running {
            self.settings.speed / 60.0 * size * LINE_SPACING
        } else {
            0.0
        };
        let seconds = ctx.input(|i| i.stable_dt).min(0.1);
        self.scroller.advance(seconds, speed);
        if self.running && self.scroller.at_end() && !self.scroller.is_stepping() {
            self.running = false;
        }
        let moving = self.running || self.scroller.is_stepping();
        if moving {
            ctx.request_repaint();
        }

        // Draw the lines that are on the page.
        let reading_y = page.y * READING_LINE;
        let top = reading_y - self.scroller.position();
        let origin = pos2(margin, top);
        let mut nudge = egui::Vec2::ZERO;
        if !moving {
            // Line up with the screen's pixels, for the sharpest still text.
            let on_screen = orientation.to_screen(screen, origin);
            let rounded = (on_screen.to_vec2() * pixels_per_point).round() / pixels_per_point;
            nudge = rounded - on_screen.to_vec2();
        }

        let [w, h] = ctx.fonts(|f| f.font_image_resolution());
        let uv_scale = vec2(1.0 / w as f32, 1.0 / h as f32);
        let mut mesh = Mesh::default();
        for row in &galley.rows {
            let bounds = row.row.visuals.mesh_bounds.translate(row.pos.to_vec2());
            let is_visible = origin.y + bounds.bottom() * enlarge >= 0.0
                && origin.y + bounds.top() * enlarge <= page.y;
            if !is_visible {
                continue;
            }
            let offset = mesh.vertices.len() as u32;
            let source = &row.row.visuals.mesh;
            mesh.indices
                .extend(source.indices.iter().map(|i| i + offset));
            mesh.vertices.extend(source.vertices.iter().map(|v| {
                let mut v = *v;
                let on_page = origin + (row.pos + v.pos.to_vec2()).to_vec2() * enlarge;
                v.pos = orientation.to_screen(screen, on_page) + nudge;
                v.uv = (v.uv.to_vec2() * uv_scale).to_pos2();
                v
            }));
        }
        let painter = ui.painter_at(screen);
        painter.add(Shape::mesh(mesh));

        // A small arrow in the margin shows the line being read.
        let half = (margin * 0.25).min(size * 0.25);
        let left = (margin - half * 2.6).max(0.0);
        let arrow: Vec<Pos2> = [
            pos2(left, reading_y - half),
            pos2(left + half * 1.5, reading_y),
            pos2(left, reading_y + half),
        ]
        .into_iter()
        .map(|p| orientation.to_screen(screen, p))
        .collect();
        painter.add(Shape::convex_polygon(arrow, BOLD_COLOR, Stroke::NONE));
    }
}

impl eframe::App for TeleprompterApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();

        self.handle_keys(&ctx);
        if let Some(path) = ctx.input(|i| {
            let file = i.raw.dropped_files.first();
            file.map(|f| f.path().to_owned())
        }) {
            self.open(&ctx, &path);
        }
        // A hand resting on the mouse should not bring the bar back.
        if ctx.input(|i| i.pointer.delta().length() > 1.5) {
            self.last_mouse_move = ctx.input(|i| i.time);
        }

        ui.painter().rect_filled(screen, 0.0, Color32::BLACK);

        // The bar goes first: the script must be the last text laid out,
        // because new letters can resize the font texture.
        if self.bar_visible(&ctx) {
            self.control_bar(&ctx);
        } else {
            self.bar_rect = Rect::NOTHING;
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        if self.document.is_some() {
            self.script_view(ui, screen);
        } else {
            self.welcome(ui, screen);
        }

        if std::mem::take(&mut self.want_open_dialog) {
            self.open_dialog(&ctx);
        }
        if std::mem::take(&mut self.want_save) {
            self.saved = self.settings;
            if let Some(storage) = frame.storage_mut() {
                eframe::App::save(self, storage);
                storage.flush();
            }
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.saved);
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

fn toggle_fullscreen(ctx: &egui::Context) {
    let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_fullscreen));
}

fn setup_style(ctx: &egui::Context) {
    // The computer's own font is easier to read from afar than egui's thin default.
    // Characters it lacks, such as Chinese, come from other system fonts.
    let candidates = [
        "/System/Library/Fonts/SFNS.ttf", // macOS
        r"C:\Windows\Fonts\SegUIVar.ttf", // Windows 11
        r"C:\Windows\Fonts\segoeui.ttf",  // Windows 10
    ];
    if let Some(font) = candidates.iter().find_map(|path| std::fs::read(path).ok()) {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("system".to_owned(), egui::FontData::from_owned(font).into());
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "system".to_owned());
        ctx.set_fonts(fonts);
    }

    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        style.visuals.text_options.subpixel_binning = false;
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.selection.stroke.color = Color32::WHITE;
        style.spacing.button_padding = vec2(10.0, 6.0);
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.interaction.selectable_labels = false;
        for font in style.text_styles.values_mut() {
            font.size = 14.0;
        }
    });
}

fn layout_job(script: &Script, font_size: f32, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    for span in &script.spans {
        let size = font_size * span.style.scale;
        let color = if span.style.bold {
            BOLD_COLOR
        } else {
            TEXT_COLOR
        };
        let weight = if span.style.bold { 700.0 } else { 500.0 };
        let mut format = TextFormat::simple(FontId::proportional(size), color);
        format.line_height = Some(size * LINE_SPACING);
        format.coords = egui::epaint::text::VariationCoords::new([(*b"wght", weight)]);
        format.italics = span.style.italic;
        if span.style.strike {
            format.strikethrough = Stroke::new(size * 0.06, color);
        }
        job.append(&span.text, 0.0, format);
    }
    job
}

fn glyph_area(script: &Script) -> f32 {
    let mut seen = HashSet::new();
    let mut area = 0.0;
    for span in &script.spans {
        for c in span.text.chars() {
            if seen.insert((c, span.style.scale.to_bits(), span.style.bold)) {
                area += span.style.scale.powi(2);
            }
        }
    }
    area
}
