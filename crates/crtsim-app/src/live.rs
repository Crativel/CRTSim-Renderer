//! Live pictures in the preview: a camera, a screen or a window through the CRT as it happens,
//! and a still with the CRT running on over it, as with only the TV on screen. Edits show on
//! the next frame. Stopping freezes the picture on screen, which is then edited and exported as
//! any other.
use crate::{
    worker::live::{Feed, Frame, Input, Settings},
    *,
};

/// The status while a person chooses what to share in their desktop's dialog.
const CHOOSE: &str = "Waiting for what you choose to share…";

/// A live picture under way. Dropping it stops the worker.
pub struct Watching {
    /// What is watched, for a live input; none for a still.
    name: Option<String>,
    /// Whether its first picture is still to come.
    waiting: bool,
    cancel: Arc<AtomicBool>,
    receive: mpsc::Receiver<Result<Frame, String>>,
    settings: Settings,
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The live inputs there are, listed again each time their menu opens, since windows come and
/// go. Listing may run FFmpeg, so it has a thread of its own.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct Inputs {
    found: Vec<crtsim_media::LiveInput>,
    asking: Option<mpsc::Receiver<Vec<crtsim_media::LiveInput>>>,
    /// The interface's frame the menu was last open in.
    seen: Option<u64>,
    /// The one watched last, to go back to.
    last: Option<crtsim_media::LiveInput>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Inputs {
    /// The menu is open: what was found, asking anew if it has just opened, or none while the
    /// first answer is still to come.
    fn open(&mut self, ctx: &egui::Context) -> Option<&[crtsim_media::LiveInput]> {
        let frame = ctx.cumulative_frame_nr();
        if self.seen.is_none_or(|seen| frame > seen + 1) {
            let (send, receive) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = send.send(crtsim_media::live_inputs());
                ctx.request_repaint();
            });
            self.asking = Some(receive);
        }
        self.seen = Some(frame);
        match self.asking.as_ref().map(mpsc::Receiver::try_recv) {
            Some(Ok(found)) => {
                self.found = found;
                self.asking = None;
            }
            // The search ended with nothing to say, so there is nothing to wait for.
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.asking = None,
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        (self.asking.is_none() || !self.found.is_empty()).then_some(&self.found)
    }
}

impl App {
    /// Whether a live input shows, rather than a file or a still.
    pub(crate) fn is_live(&self) -> bool {
        self.watching.as_ref().is_some_and(|w| w.name.is_some())
    }

    /// Whether a live input is starting, with nothing of it to show yet.
    pub(crate) fn awaits_live(&self) -> bool {
        self.is_live() && self.watching.as_ref().is_some_and(|w| w.waiting)
    }

    /// Runs the CRT over `input`, which a live input calls `name`, until stopped.
    pub(crate) fn watch(&mut self, input: Input, name: Option<String>) {
        self.stop_playback();
        if !self.lane.may_start() {
            return;
        }
        // One frame waits: more would only show later.
        let (frames, receive) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let settings = Settings::new(self.config.clone(), self.preview.sizing());
        let status = match &name {
            Some(_) if input.asks() => CHOOSE.to_owned(),
            Some(name) => format!("Live: {name}"),
            None => self.status.clone(),
        };
        if name.is_some() {
            self.screen.new_media();
        }
        self.watching = Some(Watching {
            name,
            waiting: true,
            cancel: cancel.clone(),
            receive,
            settings: settings.clone(),
        });
        self.preview.drop_pending();
        let feed = Feed {
            settings,
            frames,
            cancel,
        };
        self.start(Job::Live { input, feed }, status);
    }

    /// Stops the live picture, if one shows, keeping its last frame as the picture edited.
    pub(crate) fn stop_watching(&mut self) {
        let Some(watching) = self.watching.take() else {
            return;
        };
        if watching.waiting && watching.name.is_some() {
            // The picture on screen is still the one from before.
            self.status = "Stopped before a picture came".into();
        } else if let Some(name) = &watching.name {
            self.status = format!("Stopped {name} on this picture");
            if let Err(e) = self.source.freeze() {
                self.notices
                    .failed(Topic::Opening, format!("Cannot keep the picture: {e:#}"));
            }
        }
    }

    /// Hands the settings in use to the live picture, if one shows, for its next frame. Ones
    /// that cannot be rendered leave it as it was, and the preview says why.
    pub(crate) fn retune_watching(&mut self) {
        let Some(watching) = &self.watching else {
            return;
        };
        let sizing = self.preview.sizing();
        match sizing.of(&self.config, self.source.input().dimensions()) {
            Ok(_) => {
                watching.settings.set(self.config.clone(), sizing);
                self.preview.error = None;
            }
            Err(e) => self.preview.error = Some(format!("{e:#}")),
        }
    }

    /// Shows the newest frame of the live picture.
    pub(crate) fn tick_watching(&mut self, ctx: &egui::Context) {
        let Some(watching) = &mut self.watching else {
            return;
        };
        let name = watching.name.clone();
        match watching.receive.try_recv() {
            Ok(Ok(frame)) => {
                let first = std::mem::take(&mut watching.waiting);
                self.preview.show_live(ctx, frame.crt);
                if let (Some(name), Some(source)) = (&name, frame.source) {
                    if first {
                        self.status = format!("Live: {name}");
                    }
                    let uploads = self.view != View::Crt;
                    self.source.live(name, source, uploads);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            Ok(Err(error)) if error == crtsim_media::NOT_CHOSEN => {
                self.live_inputs.last = None;
                self.stop_playback();
                self.status = error;
            }
            Ok(Err(error)) => {
                self.stop_playback();
                self.notices.failed(Topic::Playback, error);
            }
            Err(mpsc::TryRecvError::Disconnected) => self.stop_playback(),
            Err(mpsc::TryRecvError::Empty) => {}
        }
        ctx.request_repaint_after(Duration::from_millis(8));
    }

    /// File ▸ Live input: what this computer has to watch, or, in a browser, what to ask for.
    pub(crate) fn live_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        ui.menu_button("Live input", |ui| {
            use crtsim_media::InputKind;
            let mut chosen = None;
            let inputs = match self.live_inputs.open(ctx) {
                None => {
                    ui.weak("Looking for cameras, screens and windows…");
                    &[]
                }
                Some([]) => {
                    ui.weak("No camera is connected, and this desktop shares no screen.");
                    &[]
                }
                Some(inputs) => inputs,
            };
            for (kind, heading) in [
                (InputKind::Camera, "Cameras"),
                (InputKind::Shared, "This desktop"),
                (InputKind::Screen, "Screens"),
                (InputKind::Window, "Windows"),
            ] {
                let mut of_kind = inputs.iter().filter(|i| i.kind == kind).peekable();
                if of_kind.peek().is_none() {
                    continue;
                }
                ui.weak(heading);
                for input in of_kind {
                    let button = if kind == InputKind::Shared {
                        ui.button(format!("{}…", input.name))
                            .on_hover_text("Your desktop asks what to show, in its own window.")
                    } else {
                        ui.button(shortened(&input.name))
                    };
                    if button.clicked() {
                        chosen = Some(input.clone());
                        ui.close();
                    }
                }
            }
            if let Some(input) = chosen {
                self.watch_device(input);
            }
        })
        .response
        .on_hover_text(
            "A camera, screen or window through the CRT as it happens. Stopping keeps the \
             picture on screen, to edit and export.",
        );
        #[cfg(target_arch = "wasm32")]
        ui.menu_button("Live input", |ui| {
            use crate::web_live::Kind;
            for (kind, label) in [
                (Kind::Camera, "Camera…"),
                (Kind::Screen, "Screen, window or tab…"),
            ] {
                if ui
                    .button(label)
                    .on_hover_text(
                        "Your browser asks what to show, and it stays on this device: this page \
                         sends it nowhere.",
                    )
                    .clicked()
                {
                    let (send, ctx) = (self.dialog_send.clone(), ctx.clone());
                    wasm_bindgen_futures::spawn_local(async move {
                        let asked = crate::web_live::ask(kind).await;
                        let _ = send.send(dialogs::Answer::Live(asked));
                        ctx.request_repaint();
                    });
                    ui.close();
                }
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn watch_device(&mut self, input: crtsim_media::LiveInput) {
        if input.needs_ffmpeg() && self.ffmpeg.missing() {
            self.status = "Live input needs FFmpeg".into();
            self.show_ffmpeg_setup();
            return;
        }
        self.live_inputs.last = Some(input.clone());
        let name = input.name.clone();
        self.watch(Input::Device(input), Some(name));
    }

    /// Goes back to the live input watched last, if its frozen picture is what is open.
    #[cfg(not(target_arch = "wasm32"))]
    fn watch_again(&mut self) {
        if let Some(input) = self.live_inputs.last.clone() {
            self.watch_device(input);
        }
    }

    /// The live input whose picture is on screen, live or frozen, if there is one to go back to.
    fn live_name(&self) -> Option<&str> {
        if let Some(watching) = &self.watching {
            return watching.name.as_deref();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(last) = &self.live_inputs.last {
            let frozen = *self.source.kind() == source::Kind::Picked;
            return (frozen && self.source.name() == last.name).then_some(&last.name);
        }
        None
    }

    /// Whether the controls of a live input show beneath the picture.
    pub(crate) fn has_live_controls(&self) -> bool {
        self.live_name().is_some()
    }

    /// The controls of the live input beneath the picture: stopping it, and going live again.
    pub(crate) fn live_controls(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.live_name().map(shortened) else {
            return;
        };
        let live = self.is_live();
        ui.separator();
        let mut toggle = false;
        ui.horizontal_wrapped(|ui| {
            if live {
                chrome::on_air(ui);
                toggle = ui
                    .button("⏸ Stop on this picture")
                    .on_hover_text("Keeps the picture on screen, to edit and export. Space, too.")
                    .clicked();
            } else {
                toggle = ui
                    .add_enabled(self.can_start_work(), egui::Button::new("▶ Go live again"))
                    .clicked();
            }
            ui.label(name);
        });
        if !ui.ctx().egui_wants_keyboard_input() && !self.modal_open() {
            toggle |= ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
        }
        if !toggle {
            return;
        }
        if live {
            self.stop_playback();
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            self.watch_again();
        }
    }
}

/// A window's title, short enough for a menu.
fn shortened(name: &str) -> String {
    const LONGEST: usize = 48;
    if name.chars().count() <= LONGEST {
        return name.to_owned();
    }
    let start: String = name.chars().take(LONGEST - 1).collect();
    format!("{}…", start.trim_end())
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

    /// Starts a live input called Camera and returns the worker's end of it.
    fn camera(app: &mut App, work: &mpsc::Receiver<Job>) -> Feed {
        let picture = app.source.input().clone();
        app.watch(Input::Still(picture), Some("Camera".into()));
        match work.try_recv() {
            Ok(Job::Live { feed, .. }) => feed,
            _ => panic!("expected a live picture"),
        }
    }

    fn frame(shade: u8) -> Result<Frame, String> {
        let picture = RgbaImage::from_pixel(4, 3, image::Rgba([shade, 0, 0, 255]));
        Ok(Frame {
            source: Some(Arc::new(picture.clone())),
            crt: worker::Preview::Pixels(picture),
        })
    }

    #[test]
    fn the_menu_says_it_is_looking_only_until_the_search_ends() {
        let ctx = egui::Context::default();
        let asked = || {
            let (send, receive) = mpsc::channel();
            let inputs = Inputs {
                asking: Some(receive),
                seen: Some(ctx.cumulative_frame_nr()),
                ..Default::default()
            };
            (send, inputs)
        };
        let (send, mut inputs) = asked();
        assert!(inputs.open(&ctx).is_none());
        send.send(Vec::new()).unwrap();
        assert!(inputs.open(&ctx).is_some_and(<[_]>::is_empty));

        let (send, mut inputs) = asked();
        drop(send);
        assert!(inputs.open(&ctx).is_some_and(<[_]>::is_empty));
    }

    #[test]
    fn choosing_nothing_to_share_is_not_a_failure() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        let ctx = app.ui_context.clone();
        let feed = camera(&mut app, &work);
        feed.frames
            .send(Err(crtsim_media::NOT_CHOSEN.into()))
            .unwrap();
        app.tick_watching(&ctx);
        assert!(!app.is_live() && !app.lane.is_playing());
        assert_eq!(app.status, crtsim_media::NOT_CHOSEN);
        assert!(app.live_inputs.last.is_none());
    }

    #[test]
    fn stopping_keeps_the_last_picture_to_edit_and_save() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        let ctx = app.ui_context.clone();
        let feed = camera(&mut app, &work);
        assert!(app.is_live() && app.lane.is_playing() && !app.may_preview());
        for shade in [10, 20] {
            feed.frames.send(frame(shade)).unwrap();
            app.tick_watching(&ctx);
        }
        assert_eq!(*app.source.kind(), source::Kind::Live);
        assert_eq!(app.source.input().get_pixel(0, 0)[0], 20);
        app.stop_playback();
        assert!(feed.cancel.load(Ordering::Relaxed) && app.lane.is_idle());
        assert_eq!(*app.source.kind(), source::Kind::Picked);
        assert_eq!(app.source.name(), "Camera");
        let carried = app.source.embedded(usize::MAX);
        assert_eq!(carried[0].name, "Camera.png", "a project can carry it");
        let decoded = image::load_from_memory(carried[0].contents.as_ref()).unwrap();
        assert_eq!(decoded.to_rgba8(), **app.source.input());
    }

    #[test]
    fn an_edit_shows_on_the_next_frame_and_an_impossible_one_does_not() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        let feed = camera(&mut app, &work);
        app.config.bloom = 0.25;
        app.changed();
        assert_eq!(feed.settings.get().0.bloom, 0.25);
        app.config.output = "0x100".into();
        app.changed();
        assert_eq!(feed.settings.get().0.bloom, 0.25);
        assert_ne!(feed.settings.get().0.output, "0x100");
        assert!(app.preview.error.is_some());
    }

    #[test]
    fn an_input_that_ends_says_so_and_frees_the_lane() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        let ctx = app.ui_context.clone();
        let feed = camera(&mut app, &work);
        feed.frames.send(frame(5)).unwrap();
        app.tick_watching(&ctx);
        feed.frames.send(Err("Its window closed".into())).unwrap();
        app.tick_watching(&ctx);
        assert!(!app.is_live() && app.lane.is_idle());
        assert!(app.notices.iter().any(|n| n.text == "Its window closed"));
        assert_eq!(app.source.input().get_pixel(0, 0)[0], 5);
    }

    /// A still through the real worker: the CRT runs on, and its static moves.
    #[test]
    #[ignore = "requires a Vulkan adapter"]
    fn a_still_goes_on_moving() {
        let mut app = app();
        let ctx = app.ui_context.clone();
        app.config.static_amount = 0.5;
        app.config.output = "160x120".into();
        let picture = app.source.input().clone();
        app.watch(Input::Still(picture), None);
        let watching = app.watching.as_ref().unwrap();
        let next = || match watching
            .receive
            .recv_timeout(Duration::from_secs(60))
            .unwrap()
            .unwrap()
            .crt
        {
            worker::Preview::Pixels(image) => image,
            worker::Preview::Frame(_) => panic!("this worker has its own device"),
        };
        let (first, second) = (next(), next());
        assert_eq!(first.dimensions(), (160, 120));
        assert!(first != second, "the static moved");
        app.tick_watching(&ctx);
        app.stop_playback();
        assert_eq!(*app.source.kind(), source::Kind::TestCard, "still itself");
    }
}
