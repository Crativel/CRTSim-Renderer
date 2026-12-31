//! Pictures in and out of the clipboard: a screenshot pasted opens as a file would, and the
//! CRT's picture copies at export resolution.
//!
//! egui carries text alone, so a picture is read here: on the desktop through the system's
//! clipboard, and in a browser from the page's own paste event, or, from the menu, by asking.
use crate::{project::Embedded, *};
#[cfg(not(target_arch = "wasm32"))]
use anyhow::Result;

impl App {
    /// The clipboard's shortcuts, with Ctrl or, on macOS, Command: C copies the CRT's picture and
    /// V opens a picture. Text selected in the interface is what C copies, as anywhere.
    pub(crate) fn clipboard_shortcuts(&mut self, ctx: &egui::Context) {
        type Selection = egui::text_selection::LabelSelectionState;
        let selecting = ctx.with_plugin(|labels: &mut Selection| labels.has_selection());
        if selecting != Some(true) && ctx.input(|i| i.events.contains(&egui::Event::Copy)) {
            self.copy_picture(false);
        }
        // A page has its own paste event.
        #[cfg(not(target_arch = "wasm32"))]
        if ctx.input(|i| self.paste_key.pasted(&i.events)) {
            self.paste_picture(false);
        }
    }

    /// Renders the picture on screen at export resolution and puts it in the clipboard; with
    /// `compare`, the original on its left half.
    pub(crate) fn copy_picture(&mut self, compare: bool) {
        self.stop_playback();
        if let Err(e) = self.config.validate_for(self.source.input().dimensions()) {
            self.notices
                .failed(Topic::Saving, format!("Cannot copy: {e:#}"));
            return;
        }
        let job = Job::Copy {
            input: self.source.input().clone(),
            config: self.config.clone(),
            compare,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        self.start(job, "Rendering the picture to copy…".into());
        self.lane.queued("Queued to copy");
    }

    /// Opens files handed over with their contents, unless something else is under way.
    pub(crate) fn open_handed(&mut self, files: Vec<Embedded>) {
        let name = match files.as_slice() {
            [] => return,
            [file] => file.name.clone(),
            _ => format!("{} pictures", files.len()),
        };
        self.stop_playback();
        if !self.lane.may_start() {
            self.status = format!("{name} can open once this has finished");
            return;
        }
        let opening = self.source.open_files(files, 0);
        self.start_opening(opening, format!("Loading {name}…"));
    }

    /// Opens the picture in the clipboard, or the file a file manager copied there. When it
    /// holds neither, says so only if `asked` from the menu.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn paste_picture(&mut self, asked: bool) {
        match read() {
            Ok(Some(Pasted::File(path))) => self.load(path),
            Ok(Some(Pasted::Picture(png))) => self.open_handed(vec![pasted(png)]),
            Ok(None) if asked => self.status = "There is no picture in the clipboard".into(),
            Ok(None) => {}
            Err(e) => self
                .notices
                .failed(Topic::Opening, format!("Cannot paste: {e:#}")),
        }
    }

    /// Asks the browser for the picture in the clipboard, which it may ask the person about.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn paste_picture(&mut self, _asked: bool) {
        let (send, ctx) = (self.dialog_send.clone(), self.ui_context.clone());
        self.status = "Reading the clipboard…".into();
        wasm_bindgen_futures::spawn_local(async move {
            let answer = match crate::web::read_clipboard().await {
                Ok(Some(png)) => dialogs::Answer::Picked {
                    kind: Dialog::File,
                    files: vec![pasted(png)],
                },
                Ok(None) => dialogs::Answer::NothingPasted,
                Err(e) => dialogs::Answer::PasteFailed(format!("{e:#}")),
            };
            let _ = send.send(answer);
            ctx.request_repaint();
        });
    }
}

/// A picture from the clipboard as the file it opens as.
fn pasted(png: Vec<u8>) -> Embedded {
    Embedded {
        name: "Pasted picture.png".into(),
        contents: crtsim_media::Contents(png.into()),
    }
}

/// Notices a paste. Told of Ctrl+V, egui asks the clipboard for text and says nothing when it
/// holds a picture; all that is seen is V let go without having been pressed, before or after
/// Ctrl is.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct PasteKey {
    /// Whether V was pressed by itself, and is held.
    typed: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl PasteKey {
    /// Whether these events end a paste.
    fn pasted(&mut self, events: &[egui::Event]) -> bool {
        let mut pasted = false;
        for event in events {
            if let egui::Event::Key {
                key: egui::Key::V | egui::Key::Paste,
                pressed,
                ..
            } = event
            {
                pasted |= !pressed && !self.typed;
                self.typed = *pressed;
            }
        }
        pasted
    }
}

/// What the clipboard holds that opens.
#[cfg(not(target_arch = "wasm32"))]
enum Pasted {
    File(PathBuf),
    /// A picture's pixels, as the PNG it opens and is saved in a project as.
    Picture(Vec<u8>),
}

#[cfg(not(target_arch = "wasm32"))]
fn read() -> Result<Option<Pasted>> {
    let mut clipboard = arboard::Clipboard::new()?;
    if let Ok(files) = clipboard.get().file_list() {
        if let Some(path) = files.into_iter().find(|path| path.is_file()) {
            return Ok(Some(Pasted::File(path)));
        }
    }
    let picture = match clipboard.get_image() {
        Ok(picture) => picture,
        Err(arboard::Error::ContentNotAvailable) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let image = RgbaImage::from_raw(
        picture.width as u32,
        picture.height as u32,
        picture.bytes.into_owned(),
    )
    .ok_or_else(|| anyhow::anyhow!("the picture is cut short"))?;
    let png = files::png_bytes(image, None, &Default::default())?;
    Ok(Some(Pasted::Picture(png)))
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

    /// Runs the shortcuts over one frame of `events`.
    fn press(app: &mut App, events: Vec<egui::Event>) {
        let ctx = app.ui_context.clone();
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.clipboard_shortcuts(ui.ctx()))
            .textures_delta
            .clear();
    }

    #[test]
    fn copying_renders_the_picture_as_an_export_would() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        press(&mut app, vec![egui::Event::Copy]);
        let Ok(Job::Copy {
            input,
            config,
            compare,
            ..
        }) = work.try_recv()
        else {
            panic!("expected a picture to copy");
        };
        assert!(Arc::ptr_eq(&input, app.source.input()));
        assert!(config == app.config && !compare);
        assert!(app.lane.is_exporting(), "it can be cancelled");
    }

    #[test]
    fn a_pasted_picture_opens_and_a_project_carries_it() {
        let mut app = app();
        let (work, _previews) = app.capture_jobs();
        let png = files::png_bytes(RgbaImage::new(5, 4), None, &Default::default()).unwrap();
        app.open_handed(vec![pasted(png.clone())]);
        assert!(matches!(work.try_recv(), Ok(Job::LoadBytes { .. })));
        let image = RgbaImage::new(5, 4);
        app.lane.finished();
        let arrived = app.source.loaded(Ok(worker::Loaded {
            path: "Pasted picture.png".into(),
            name: "Pasted picture.png".into(),
            thumbnail: image.clone(),
            image,
            timeline: None,
            note: None,
        }));
        assert!(arrived.opened.is_ok());
        assert_eq!(*app.source.kind(), source::Kind::Picked);
        let carried = app.source.embedded(1024 * 1024);
        assert_eq!(carried, [pasted(png)]);
        assert!(app.source.embedded(3).is_empty(), "too large to carry");
        // Another source leaves it behind.
        app.show_test_card();
        assert!(app.source.embedded(1024 * 1024).is_empty());
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn a_paste_is_seen_as_the_key_is_let_go() {
        let v = |pressed| egui::Event::Key {
            key: egui::Key::V,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut key = PasteKey::default();
        assert!(key.pasted(&[v(false)]), "its press was taken for the paste");
        assert!(!key.pasted(&[v(true)]) && !key.pasted(&[v(false)]), "typed");
        assert!(!key.pasted(&[v(true), v(false)]));
        assert!(key.pasted(&[v(false)]));
    }
}
