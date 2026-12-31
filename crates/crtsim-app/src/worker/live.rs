//! The CRT running on by itself: over a live input's newest picture, or over one that stands
//! still, as with only the TV on screen. Its beam draws sixty pictures a second whatever the
//! source does, as a set's would, so static moves and patterns alternate.
use super::{pause, Graphics, Preview};
use crate::preview::Sizing;
use anyhow::{ensure, Result};
use crtsim_core::{config::Config, Sequence};
use eframe::egui;
use image::RgbaImage;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::Duration,
};
use web_time::Instant;

/// How long each picture shows.
const TICK: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// What the CRT shows.
#[derive(Clone)]
pub enum Input {
    /// A picture that stands still.
    Still(Arc<RgbaImage>),
    /// A camera, screen or window of this computer.
    #[cfg(not(target_arch = "wasm32"))]
    Device(crtsim_media::LiveInput),
    /// The camera or screen this page was given last.
    #[cfg(target_arch = "wasm32")]
    Page,
}

impl Input {
    /// Whether opening it asks the person what to show first.
    pub fn asks(&self) -> bool {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Device(device) => device.kind == crtsim_media::InputKind::Shared,
            _ => false,
        }
    }
}

/// The settings a live picture renders with, and how large, shared between the interface, which
/// replaces them as they are edited, and the worker, which takes them as it starts each frame.
#[derive(Clone)]
pub struct Settings(Arc<Mutex<(Arc<Config>, Sizing)>>);

impl Settings {
    pub fn new(config: Config, sizing: Sizing) -> Self {
        Self(Arc::new(Mutex::new((Arc::new(config), sizing))))
    }

    pub fn get(&self) -> (Arc<Config>, Sizing) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set(&self, config: Config, sizing: Sizing) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = (Arc::new(config), sizing);
    }
}

/// One picture of a live CRT.
pub struct Frame {
    /// The picture it is of, when that is a new one.
    pub source: Option<Arc<RgbaImage>>,
    pub crt: Preview,
}

/// The worker's end of a live picture: the settings to render with, where to send the frames,
/// and the flag that says to stop.
pub struct Feed {
    pub settings: Settings,
    pub frames: mpsc::SyncSender<Result<Frame, String>>,
    pub cancel: Arc<AtomicBool>,
}

/// Where the newest picture comes from.
enum Pictures {
    Still(Option<Arc<RgbaImage>>),
    #[cfg(not(target_arch = "wasm32"))]
    Device(crtsim_media::Live),
    #[cfg(target_arch = "wasm32")]
    Page(crate::web_live::Capture),
}

impl Pictures {
    fn open(input: Input, cancel: &Arc<AtomicBool>) -> Result<Self> {
        let _ = cancel;
        Ok(match input {
            Input::Still(picture) => Self::Still(Some(picture)),
            #[cfg(not(target_arch = "wasm32"))]
            Input::Device(device) => Self::Device(crtsim_media::Live::open(&device, cancel)?),
            #[cfg(target_arch = "wasm32")]
            Input::Page => Self::Page(crate::web_live::take()?),
        })
    }

    /// The newest picture, if one has come since the last was taken.
    fn newest(&mut self) -> Result<Option<Arc<RgbaImage>>> {
        match self {
            Self::Still(picture) => Ok(picture.take()),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Device(live) => Ok(live.newest()?.map(Arc::new)),
            #[cfg(target_arch = "wasm32")]
            Self::Page(capture) => Ok(capture.newest()?.map(Arc::new)),
        }
    }
}

/// Renders `input` until told to stop, a frame for each sixtieth of a second the interface and
/// the graphics keep up with. An error, the input's end among them, is sent as the last frame.
pub(super) async fn watch(graphics: &mut Graphics, ctx: &egui::Context, input: Input, feed: &Feed) {
    let watched = graphics
        .guard("Graphics device failed while rendering live", async |g| {
            let shared = g.gpu.render_state().is_some();
            let renderer = g.renderer(|| {}).await?;
            let mut pictures = Pictures::open(input, &feed.cancel)?;
            let mut sequence = Sequence::clip();
            let mut picture: Option<Arc<RgbaImage>> = None;
            let (mut due, mut last) = (Instant::now(), None::<Instant>);
            loop {
                ensure!(!feed.cancel.load(Ordering::Relaxed), "Stopped");
                let now = Instant::now();
                if now < due {
                    pause(due - now).await;
                    continue;
                }
                let source = pictures.newest()?;
                picture = source.clone().or(picture);
                let Some(picture) = &picture else {
                    pause(TICK / 4).await;
                    continue;
                };
                // On time, each frame starts a sixtieth after the last; late, from now.
                due = (due + TICK).max(now);
                let (config, sizing) = feed.settings.get();
                let config = sizing.of(&config, picture.dimensions())?;
                let lasted = last.replace(now).map_or(TICK, |last| now - last);
                sequence.lasted(lasted.as_secs_f64());
                renderer
                    .frame(&mut sequence, picture, &config, Some(&feed.cancel), |_| {})
                    .await?;
                let crt = if shared {
                    renderer.show(&sequence).map(Preview::Frame)?
                } else {
                    renderer.read(&mut sequence).await.map(Preview::Pixels)?
                };
                send(feed, Ok(Frame { source, crt }), ctx).await?;
            }
        })
        .await;
    let stopped: Result<()> = watched;
    if let Err(error) = stopped {
        let _ = send(feed, Err(format!("{error:#}")), ctx).await;
    }
    ctx.request_repaint();
}

/// Hands `item` to the interface, waiting until it has taken the one before.
async fn send(feed: &Feed, mut item: Result<Frame, String>, ctx: &egui::Context) -> Result<()> {
    loop {
        ensure!(!feed.cancel.load(Ordering::Relaxed), "Stopped");
        match feed.frames.try_send(item) {
            Ok(()) => {
                ctx.request_repaint();
                return Ok(());
            }
            Err(mpsc::TrySendError::Full(back)) => item = back,
            Err(mpsc::TrySendError::Disconnected(_)) => anyhow::bail!("Stopped"),
        }
        pause(Duration::from_millis(2)).await;
    }
}
