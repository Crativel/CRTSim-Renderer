//! Only the TV on screen: the interface hidden, the picture filling the screen on black and
//! rendered at the screen's own size. A still has the CRT running on over it, a clip plays round
//! and round, a live input goes on, and a slideshow moves through a folder of any of them.
use crate::{worker::live::Input, *};

/// How long a slideshow stays on a picture, and at least on a clip, which plays to its end.
const STAY: Duration = Duration::from_secs(12);
/// How long the pointer shows after it last moved.
const POINTER: Duration = Duration::from_secs(2);
/// How long the keys are told once it starts, or once the pointer moves.
const HINT: Duration = Duration::from_secs(4);

pub struct Tv {
    /// When the pointer last moved, or when this started.
    moved: Instant,
    /// Whether the picture was stopped with Space, or could not be started.
    held: bool,
    /// Whether the window has been seen filling the screen, so that leaving that by the
    /// window's or the browser's own means leaves this too.
    filled: bool,
    /// The folder being shown, if one is.
    show: Option<Show>,
}

/// A slideshow's files, and where it is.
struct Show {
    files: Vec<batch::File>,
    at: usize,
    since: Instant,
}

impl Show {
    /// Moves `by` files on, round from the last to the first, and says which that is.
    fn step(&mut self, by: isize) -> batch::File {
        self.at = (self.at as isize + by).rem_euclid(self.files.len() as isize) as usize;
        self.since = Instant::now();
        self.files[self.at].clone()
    }
}

impl App {
    /// Whether only the TV shows.
    pub(crate) fn tv_on(&self) -> bool {
        self.tv.is_some()
    }

    /// Hides the interface, leaving the TV.
    pub(crate) fn start_tv(&mut self, ctx: &egui::Context) {
        if self.tv.is_some() {
            return;
        }
        self.tv = Some(Tv {
            moved: Instant::now(),
            held: false,
            filled: false,
            show: None,
        });
        fill_screen(ctx, true);
    }

    /// Hides the interface and shows `files` in turn.
    pub(crate) fn start_slideshow(&mut self, files: Vec<batch::File>, ctx: &egui::Context) {
        let missing = self.ffmpeg.missing();
        let files: Vec<_> = files
            .into_iter()
            .filter(|file| {
                let kind = crtsim_media::MediaKind::of(&file.path);
                !(missing && kind == crtsim_media::MediaKind::Video)
            })
            .collect();
        if files.is_empty() {
            self.status = "There are no pictures or clips there to show".into();
            return;
        }
        self.start_tv(ctx);
        let mut show = Show {
            files,
            at: 0,
            since: Instant::now(),
        };
        let first = show.step(0);
        if let Some(tv) = &mut self.tv {
            tv.show = Some(show);
        }
        self.show_file(first);
    }

    /// Brings the interface back.
    pub(crate) fn stop_tv(&mut self, ctx: &egui::Context) {
        if self.tv.take().is_none() {
            return;
        }
        fill_screen(ctx, false);
        // A still stops where it is; a live input and a clip go on in the preview.
        if self.watching.is_some() && !self.is_live() {
            self.stop_playback();
        }
        self.preview.fill = None;
        if let Some(playback) = &self.playback {
            playback.set_looping(self.loop_playback);
        }
        self.changed();
    }

    fn show_file(&mut self, file: batch::File) {
        match file.contents {
            Some(contents) => self.open_handed(vec![project::Embedded {
                name: file.path.to_string_lossy().into_owned(),
                contents,
            }]),
            None => self.load(file.path),
        }
    }

    /// Keeps the TV showing: starts what is open, and moves a slideshow on.
    fn tick_tv(&mut self) {
        let Some(tv) = &mut self.tv else {
            return;
        };
        if self.lane.is_working() || tv.held {
            return;
        }
        if let Some(show) = tv.show.as_mut().filter(|show| show.files.len() > 1) {
            let clip = self
                .source
                .timeline
                .as_ref()
                .map_or(0., |t| t.video.duration);
            if show.since.elapsed() >= STAY.max(Duration::from_secs_f64(clip.clamp(0., 86_400.))) {
                let next = show.step(1);
                self.show_file(next);
                return;
            }
        }
        if self.playback.is_some() || self.watching.is_some() {
            return;
        }
        // Stopped again at once, it would only fail again.
        tv.held = true;
        if self.source.timeline.is_some() {
            self.start_playback();
        } else {
            self.watch(Input::Still(self.source.input().clone()), None);
        }
        let started = self.playback.is_some() || self.watching.is_some();
        if let Some(tv) = &mut self.tv {
            tv.held = !started;
        }
    }

    /// The keys that work with the interface hidden.
    fn tv_keys(&mut self, ctx: &egui::Context) {
        let pressed = |key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::Escape) || pressed(SHORTCUT_TV) {
            self.stop_tv(ctx);
            return;
        }
        let step = if pressed(egui::Key::ArrowRight) {
            1
        } else if pressed(egui::Key::ArrowLeft) {
            -1
        } else {
            0
        };
        let hold = pressed(egui::Key::Space);
        let busy = self.lane.is_working();
        let Some(tv) = &mut self.tv else {
            return;
        };
        if let Some(show) = tv.show.as_mut().filter(|_| step != 0 && !busy) {
            let next = show.step(step);
            tv.held = false;
            self.show_file(next);
            return;
        }
        if hold && !busy {
            tv.held = !tv.held;
            if tv.held {
                self.stop_playback();
            }
        }
    }

    /// Draws the TV alone, over the whole window.
    pub(crate) fn tv_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        self.tv_keys(ctx);
        self.tick_tv();
        let filled = fills_screen(ctx);
        let Some(tv) = &mut self.tv else {
            return;
        };
        let left = tv.filled && !filled;
        tv.filled |= filled;
        if ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down()) {
            tv.moved = Instant::now();
        }
        let still = tv.moved.elapsed();
        if left {
            self.stop_tv(ctx);
            return;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
            .show(ui, |ui| {
                let (screen, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
                let scale = ctx.pixels_per_point();
                let pixels = screen.size() * scale;
                let fill = Some((pixels.x.round() as u32, pixels.y.round() as u32));
                if self.preview.fill != fill && pixels.min_elem() >= 1. {
                    self.preview.fill = fill;
                    self.changed();
                }
                if let Some(picture) = self.preview.picture() {
                    let shown = placed(picture.size, screen, scale);
                    let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
                    ui.painter()
                        .image(picture.id, shown, whole, egui::Color32::WHITE);
                    self.screen.paint(ui, shown);
                }
                if still < HINT {
                    self.tv_hint(ui, screen, still);
                }
                if still > POINTER {
                    ctx.set_cursor_icon(egui::CursorIcon::None);
                }
                if response.double_clicked() {
                    self.stop_tv(ctx);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    /// The keys, along the bottom of the screen, fading once the pointer rests.
    fn tv_hint(&self, ui: &egui::Ui, screen: egui::Rect, still: Duration) {
        let left = (HINT - still).as_secs_f32();
        let shade = |alpha: f32| (alpha * left.min(1.)) as u8;
        let show = self.tv.as_ref().and_then(|tv| tv.show.as_ref());
        let mut keys = String::from("Esc brings the interface back · Space pauses");
        if let Some(show) = show {
            keys += &format!(
                " · Left and Right move on · {} of {}",
                show.at + 1,
                show.files.len()
            );
        }
        let galley = ui.painter().layout_no_wrap(
            keys,
            egui::FontId::proportional(15.),
            egui::Color32::from_white_alpha(shade(230.)),
        );
        let place = egui::Align2::CENTER_BOTTOM
            .anchor_size(screen.center_bottom() - egui::vec2(0., 28.), galley.size());
        ui.painter().rect_filled(
            place.expand2(egui::vec2(14., 7.)),
            4.,
            egui::Color32::from_black_alpha(shade(170.)),
        );
        ui.painter().galley(place.min, galley, egui::Color32::WHITE);
    }
}

/// Where a picture `size` pixels large goes on `screen`, in points of `scale` pixels: in the
/// middle, and on whole pixels, so a picture rendered for the screen is not smoothed.
fn placed(size: egui::Vec2, screen: egui::Rect, scale: f32) -> egui::Rect {
    let pixels = screen.size() * scale;
    let fit = (pixels.x / size.x).min(pixels.y / size.y);
    // Rendered to fit, it is a rounding away from doing so.
    let fit = if (size * (fit - 1.)).abs().max_elem() < 1. {
        1.
    } else {
        fit
    };
    let shown = size * fit;
    let corner = ((pixels - shown) / 2.).round();
    egui::Rect::from_min_size(screen.min + corner / scale, shown / scale)
}

fn fill_screen(ctx: &egui::Context, fill: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
        crate::web::fill_screen(fill);
    }
    #[cfg(not(target_arch = "wasm32"))]
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fill));
}

fn fills_screen(ctx: &egui::Context) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
        crate::web::fills_screen()
    }
    #[cfg(not(target_arch = "wasm32"))]
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new(
            &egui::Context::default(),
            worker::Gpu::Own(wgpu::Backends::PRIMARY),
            Ok(app_data::Store::temporary()),
            None,
            Some(Smoke::new("unused-smoke.png".into())),
        );
        app.show_welcome = false;
        app
    }

    /// Draws a frame of the TV on a screen of `size` points, with `keys` pressed.
    fn draw(app: &mut App, size: [f32; 2], keys: &[egui::Key]) {
        let ctx = app.ui_context.clone();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
            events: keys
                .iter()
                .map(|&key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect(),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            if app.tv_on() {
                app.tv_ui(ui);
            }
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn a_still_runs_on_at_the_screens_size_until_escape() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        app.config.output = "1280x960".into();
        let ctx = app.ui_context.clone();
        app.start_tv(&ctx);
        draw(&mut app, [1920., 1080.], &[]);
        draw(&mut app, [1920., 1080.], &[]);
        let Ok(Job::Live {
            input: Input::Still(picture),
            feed,
        }) = work.try_recv()
        else {
            panic!("expected the still to run on");
        };
        assert!(Arc::ptr_eq(&picture, app.source.input()));
        let (config, sizing) = feed.settings.get();
        let shown = sizing.of(&config, picture.dimensions()).unwrap();
        assert_eq!(
            shown.output_size(picture.dimensions()).unwrap(),
            (1440, 1080)
        );
        draw(&mut app, [1920., 1080.], &[egui::Key::Escape]);
        assert!(!app.tv_on() && app.lane.is_idle());
        assert!(feed.cancel.load(Ordering::Relaxed));
        assert_eq!(app.preview.fill, None);
        assert_eq!(app.config.output, "1280x960", "the export's size is kept");
    }

    #[test]
    fn a_slideshow_goes_round_in_both_directions() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        let ctx = app.ui_context.clone();
        let files = ["a.png", "b.png", "c.png"]
            .map(|name| batch::File::from(PathBuf::from(name)))
            .to_vec();
        app.start_slideshow(files, &ctx);
        let opened = |app: &mut App| {
            let Ok(Job::Load(path, _)) = work.try_recv() else {
                panic!("expected a picture to open");
            };
            app.lane.finished();
            file_name(&path)
        };
        assert_eq!(opened(&mut app), "a.png");
        draw(&mut app, [640., 480.], &[egui::Key::ArrowLeft]);
        assert_eq!(opened(&mut app), "c.png");
        draw(&mut app, [640., 480.], &[egui::Key::ArrowRight]);
        assert_eq!(opened(&mut app), "a.png");
        // Its time up, the next comes by itself, unless Space holds the picture.
        let long_ago = Instant::now().checked_sub(STAY).unwrap();
        let wait = |app: &mut App| {
            app.tv.as_mut().unwrap().show.as_mut().unwrap().since = long_ago;
        };
        wait(&mut app);
        draw(&mut app, [640., 480.], &[egui::Key::Space]);
        assert!(work.try_recv().is_err(), "held");
        draw(&mut app, [640., 480.], &[egui::Key::Space]);
        assert_eq!(opened(&mut app), "b.png");
    }

    #[test]
    fn a_picture_rendered_for_the_screen_lands_on_its_pixels() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 720.));
        // Two pixels to a point, and an odd pixel left over.
        let shown = placed(egui::vec2(1921., 1440.), screen, 2.);
        assert_eq!(shown.size() * 2., egui::vec2(1921., 1440.));
        assert_eq!((shown.min.x * 2.).fract(), 0.);
        // One of another size is fitted.
        let shown = placed(egui::vec2(640., 480.), screen, 2.);
        assert_eq!(shown.height(), 720.);
    }
}
