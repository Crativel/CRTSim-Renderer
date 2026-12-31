//! The browser's cameras and shared screens. The browser asks the person which to show, and
//! gives a stream that a video element plays; each new picture is drawn into a canvas and read.
//! What is given is kept here for the worker, whose jobs carry only plain data.
use anyhow::{anyhow, ensure, Context, Result};
use image::RgbaImage;
use std::cell::RefCell;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlVideoElement, MediaStream, MediaStreamTrack, MediaStreamTrackState};

/// The longest side a picture is read at, as on the desktop.
const LONGEST: f64 = 1920.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Camera,
    Screen,
}

thread_local! {
    /// The stream given last, until the worker takes it.
    static GIVEN: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

/// Asks the browser for a stream of `kind`, and keeps it for `take`: what it is called, or none
/// if the person declined.
pub async fn ask(kind: Kind) -> Result<Option<String>> {
    let devices = web_sys::window()
        .context("No browser window")?
        .navigator()
        .media_devices()
        .map_err(|_| anyhow!("This browser offers pages no live input here"))?;
    let asked = match kind {
        Kind::Camera => {
            let wanted = web_sys::MediaStreamConstraints::new();
            wanted.set_video(&JsValue::TRUE);
            devices.get_user_media_with_constraints(&wanted)
        }
        Kind::Screen => devices.get_display_media(),
    }
    .map_err(|_| anyhow!("This browser cannot share that with a page"))?;
    let stream: MediaStream = match JsFuture::from(asked).await {
        Ok(stream) => stream.unchecked_into(),
        Err(error) => {
            let error: web_sys::DomException = error.unchecked_into();
            if error.name() == "NotAllowedError" || error.name() == "AbortError" {
                return Ok(None);
            }
            return Err(anyhow!("The browser gave no picture: {}", error.message()));
        }
    };
    let capture = Capture::new(stream)?;
    let name = match capture.track.label() {
        label if label.is_empty() || label.contains("://") || kind == Kind::Screen => match kind {
            Kind::Camera => "Camera".to_owned(),
            Kind::Screen => "Shared screen".to_owned(),
        },
        label => label,
    };
    GIVEN.set(Some(capture));
    Ok(Some(name))
}

/// The stream given last.
pub fn take() -> Result<Capture> {
    GIVEN.take().context("The browser gave nothing to show")
}

/// A stream playing. Dropping it stops the camera or the sharing.
pub struct Capture {
    stream: MediaStream,
    track: MediaStreamTrack,
    video: HtmlVideoElement,
    context: web_sys::OffscreenCanvasRenderingContext2d,
    /// The time of the picture read last, in the stream's own seconds.
    read: f64,
}

impl Capture {
    fn new(stream: MediaStream) -> Result<Self> {
        let track = stream
            .get_video_tracks()
            .get(0)
            .dyn_into::<MediaStreamTrack>()
            .map_err(|_| anyhow!("The browser gave a stream without a picture"))?;
        let video: HtmlVideoElement = web_sys::window()
            .and_then(|window| window.document())
            .context("No document")?
            .create_element("video")
            .map_err(failed)?
            .unchecked_into();
        video.set_muted(true);
        // An iPhone otherwise plays it full screen.
        let _ = video.set_attribute("playsinline", "");
        video.set_src_object(Some(&stream));
        let _ = video.play().map_err(failed)?;
        let canvas = web_sys::OffscreenCanvas::new(1, 1).map_err(failed)?;
        // Every picture is read back, which a canvas kept in memory does faster.
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"willReadFrequently".into(), &JsValue::TRUE);
        let context = canvas
            .get_context_with_context_options("2d", &options)
            .map_err(failed)?
            .context("The browser gave no canvas to draw on")?
            .unchecked_into();
        Ok(Self {
            stream,
            track,
            video,
            context,
            read: -1.,
        })
    }

    /// The newest picture, if one has come since the last was read. An error once the person
    /// has stopped sharing, or the camera has gone.
    pub fn newest(&mut self) -> Result<Option<RgbaImage>> {
        ensure!(
            self.track.ready_state() != MediaStreamTrackState::Ended,
            "The live input has ended"
        );
        let (width, height) = (
            f64::from(self.video.video_width()),
            f64::from(self.video.video_height()),
        );
        let time = self.video.current_time();
        let ready = self.video.ready_state() >= web_sys::HtmlMediaElement::HAVE_CURRENT_DATA;
        if !ready || width < 1. || height < 1. || time == self.read {
            return Ok(None);
        }
        self.read = time;
        let scale = (LONGEST / width.max(height)).min(1.);
        let (width, height) = (
            (width * scale).round().max(1.),
            (height * scale).round().max(1.),
        );
        let canvas = self.context.canvas();
        if (f64::from(canvas.width()), f64::from(canvas.height())) != (width, height) {
            canvas.set_width(width as u32);
            canvas.set_height(height as u32);
        }
        self.context
            .draw_image_with_html_video_element_and_dw_and_dh(&self.video, 0., 0., width, height)
            .map_err(failed)?;
        let pixels = self
            .context
            .get_image_data(0., 0., width, height)
            .map_err(failed)?
            .data()
            .0;
        RgbaImage::from_raw(width as u32, height as u32, pixels)
            .context("The picture's pixels are cut short")
            .map(Some)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        for track in self.stream.get_tracks().iter() {
            track.unchecked_into::<MediaStreamTrack>().stop();
        }
        self.video.set_src_object(None);
    }
}

fn failed(error: JsValue) -> anyhow::Error {
    anyhow!("{error:?}")
}
