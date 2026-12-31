//! File dialogs: what each one offers, and what happens with what is chosen. Every dialog
//! answers on one channel. On the desktop each opens on a thread of its own, since native
//! dialogs block; in a browser, files are picked as a name and bytes, and saves download.
use crate::export_ui::ExportFormat;
use crate::worker::Export;
use crate::*;
use crtsim_shader_ports::Host;
#[cfg(not(target_arch = "wasm32"))]
use std::panic::AssertUnwindSafe;

#[derive(Clone, Copy)]
pub(crate) enum Dialog {
    OpenProject,
    SaveProject,
    Lut,
    File,
    /// Any one of an image sequence's frames; in a browser, all of them.
    Sequence,
    ExportVideo,
    ImportPreset,
    LoadPreset,
    SavePreset,
    Export,
    /// The original beside the CRT, in one PNG.
    ExportCompared,
    /// A look as a preset of a shader port.
    Port(Host),
    ContactSheet,
    /// An ICC profile to write PNG stills in.
    ColorProfile,
}

/// What a dialog is asked for.
pub(crate) enum Request {
    /// One file, as `Dialog` says.
    File(Dialog),
    /// Files for new batch jobs, unless they were dropped on the window, then the folder their
    /// exports go to. The jobs keep these settings, the ones on screen when it was asked.
    Batch {
        settings: Box<batch::Settings>,
        sources: Option<Vec<batch::File>>,
    },
    /// A folder whose pictures and clips are shown in turn; in a browser, the files.
    Slideshow,
    /// A folder to render new files from.
    #[cfg(not(target_arch = "wasm32"))]
    WatchFolder,
}

/// What a dialog answered.
pub(crate) enum Answer {
    Cancelled,
    File(Dialog, PathBuf),
    Batch {
        settings: Box<batch::Settings>,
        sources: Vec<batch::File>,
        folder: PathBuf,
    },
    /// The files of a slideshow, in order.
    Slideshow(Vec<batch::File>),
    #[cfg(not(target_arch = "wasm32"))]
    WatchFolder(PathBuf),
    /// The dialog closed without answering, as when it fails to open.
    Failed,
    /// Files a browser handed over: their names and contents, never a path.
    #[cfg(target_arch = "wasm32")]
    Picked {
        kind: Dialog,
        files: Vec<project::Embedded>,
    },
    /// The browser gave this page a camera or a screen, called so; none if the person
    /// declined.
    #[cfg(target_arch = "wasm32")]
    Live(anyhow::Result<Option<String>>),
    /// Files dropped on a browser page.
    #[cfg(target_arch = "wasm32")]
    Dropped(Vec<project::Embedded>),
    /// The clipboard, asked for from the menu, holds no picture.
    #[cfg(target_arch = "wasm32")]
    NothingPasted,
    /// The browser would not read the clipboard, and why.
    #[cfg(target_arch = "wasm32")]
    PasteFailed(String),
}

#[cfg(not(target_arch = "wasm32"))]
impl Request {
    /// Shows the dialog and waits for its answer.
    fn ask(self, export: ExportFormat) -> Answer {
        match self {
            Self::File(kind) => {
                let chooser = kind.chooser(export);
                let dialog = rfd::FileDialog::new().add_filter(chooser.filter, &chooser.extensions);
                let path = match chooser.save_as {
                    None => dialog.pick_file(),
                    Some(name) => {
                        let extension = chooser.extensions[0];
                        dialog
                            .set_file_name(format!("{name}.{extension}"))
                            .save_file()
                            .and_then(|path| with_extension_confirmed(path, extension))
                    }
                };
                path.map_or(Answer::Cancelled, |path| Answer::File(kind, path))
            }
            Self::Slideshow => {
                let folder = rfd::FileDialog::new().set_title("Folder to show");
                match folder.pick_folder() {
                    Some(folder) => Answer::Slideshow(
                        files::media_in(&folder)
                            .into_iter()
                            .map(batch::File::from)
                            .collect(),
                    ),
                    None => Answer::Cancelled,
                }
            }
            Self::WatchFolder => {
                let folder = rfd::FileDialog::new().set_title("Folder to watch");
                folder
                    .pick_folder()
                    .map_or(Answer::Cancelled, Answer::WatchFolder)
            }
            Self::Batch { settings, sources } => {
                let Some(sources) = sources.or_else(|| {
                    rfd::FileDialog::new()
                        .add_filter("Images and videos", &files::media_extensions())
                        .pick_files()
                        .map(|paths| paths.into_iter().map(batch::File::from).collect())
                }) else {
                    return Answer::Cancelled;
                };
                // The destination is asked for only once there are files to send to it, and
                // starts where the first of them is.
                let mut folder = rfd::FileDialog::new();
                if let Some(beside) = sources[0].path.parent() {
                    folder = folder.set_directory(beside);
                }
                match folder.set_title("Batch export destination").pick_folder() {
                    Some(folder) => Answer::Batch {
                        settings,
                        sources,
                        folder,
                    },
                    None => Answer::Cancelled,
                }
            }
        }
    }
}

/// What a file dialog offers: the files it filters for and, when it saves, the name it suggests.
struct Chooser {
    filter: &'static str,
    extensions: Vec<&'static str>,
    /// For a save dialog, the suggested file name before its extension, the filter's only one.
    save_as: Option<String>,
}

impl Dialog {
    fn chooser(self, export: ExportFormat) -> Chooser {
        let (filter, extensions, save_as) = match self {
            Self::OpenProject => ("CRT project", vec![project::EXTENSION], None),
            Self::SaveProject => ("CRT project", vec![project::EXTENSION], Some("project")),
            Self::Lut => ("3D color LUT", vec!["cube"], None),
            Self::File => ("Images and videos", files::media_extensions(), None),
            Self::Sequence => (
                "Numbered pictures",
                crtsim_core::input::IMAGE_EXTENSIONS.to_vec(),
                None,
            ),
            Self::ExportVideo => (export.filter(), vec![export.extension()], Some("rendered")),
            Self::ImportPreset => (
                "Rendered image/video",
                [&["png"], crtsim_media::VIDEO_EXTENSIONS].concat(),
                None,
            ),
            Self::LoadPreset => ("CRT preset", vec!["json"], None),
            Self::SavePreset => ("CRT preset", vec!["json"], Some("my-crt")),
            Self::Export => ("PNG image", vec!["png"], Some("rendered")),
            Self::ExportCompared => ("PNG image", vec!["png"], Some("before-and-after")),
            Self::Port(host) => {
                return Chooser {
                    filter: host.port_name(),
                    extensions: vec!["zip"],
                    save_as: Some(format!("my-crt-{}", host.slug())),
                }
            }
            Self::ContactSheet => ("PNG image", vec!["png"], Some("contact-sheet")),
            Self::ColorProfile => ("ICC colour profile", vec!["icc", "icm"], None),
        };
        Chooser {
            filter,
            extensions,
            save_as: save_as.map(String::from),
        }
    }
}

/// Native dialogs confirm the path they return. Where it lacks the extension and one is appended,
/// the actual destination is confirmed too, rather than silently replacing another file.
#[cfg(not(target_arch = "wasm32"))]
fn with_extension_confirmed(mut path: PathBuf, extension: &str) -> Option<PathBuf> {
    if path.extension().is_some() {
        return Some(path);
    }
    path.set_extension(extension);
    let replace = !path.exists()
        || rfd::MessageDialog::new()
            .set_title("Replace file?")
            .set_description(format!("Replace {}?", path.display()))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes;
    replace.then_some(path)
}

impl App {
    /// Opens a dialog for one file of `kind`.
    pub(crate) fn dialog(&mut self, kind: Dialog, ctx: &egui::Context) {
        self.ask(Request::File(kind), ctx);
    }

    /// Opens the dialog `request` asks for, on a thread of its own, since native dialogs block.
    /// Edits are frozen while it is open, so its answer is applied to the settings that were on
    /// screen.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ask(&mut self, request: Request, ctx: &egui::Context) {
        self.stop_playback();
        self.dialog_open = true;
        let send = self.dialog_send.clone();
        let ctx = ctx.clone();
        let export = self.export_format;
        std::thread::spawn(move || {
            // A dialog that fails must still answer, or the interface stays frozen.
            let answer = std::panic::catch_unwind(AssertUnwindSafe(|| request.ask(export)))
                .unwrap_or(Answer::Failed);
            let _ = send.send(answer);
            ctx.request_repaint();
        });
    }

    /// Applies the dialogs that have closed since the last frame.
    pub(crate) fn receive_dialogs(&mut self) {
        while let Ok(answer) = self.dialog_receive.try_recv() {
            self.dialog_open = false;
            match answer {
                Answer::Cancelled => {}
                Answer::File(kind, path) => self.chosen(kind, path),
                Answer::Batch {
                    settings,
                    sources,
                    folder,
                } => self.add_batch_jobs(&settings, sources, &folder),
                #[cfg(not(target_arch = "wasm32"))]
                Answer::WatchFolder(folder) => self.watch_folder(&folder),
                Answer::Slideshow(files) => self.start_slideshow(files, &self.ui_context.clone()),
                Answer::Failed => self
                    .notices
                    .failed(Topic::Opening, "File chooser closed unexpectedly"),
                #[cfg(target_arch = "wasm32")]
                Answer::Picked { kind, files } => self.picked(kind, files),
                #[cfg(target_arch = "wasm32")]
                Answer::Live(Ok(Some(name))) => {
                    self.watch(worker::live::Input::Page, Some(name));
                }
                #[cfg(target_arch = "wasm32")]
                Answer::Live(Ok(None)) => self.status = "Nothing was shared".into(),
                #[cfg(target_arch = "wasm32")]
                Answer::Live(Err(e)) => {
                    self.notices.failed(Topic::Opening, format!("{e:#}"));
                }
                #[cfg(target_arch = "wasm32")]
                Answer::Dropped(files) => self.dropped_files(files),
                #[cfg(target_arch = "wasm32")]
                Answer::NothingPasted => {
                    self.status = "There is no picture in the clipboard".into();
                }
                #[cfg(target_arch = "wasm32")]
                Answer::PasteFailed(e) => self
                    .notices
                    .failed(Topic::Opening, format!("Cannot paste: {e}")),
            }
        }
    }

    fn chosen(&mut self, kind: Dialog, path: PathBuf) {
        match kind {
            Dialog::OpenProject => self.open_project(path),
            Dialog::SaveProject => self.save_project_file(path),
            Dialog::Lut => self.bring_file(incoming::Purpose::Lut, incoming::File::Path(path)),
            Dialog::File => self.load(path),
            Dialog::Sequence => match crtsim_media::Pattern::of_frame(&path) {
                Some(pattern) => self.load(pattern.path()),
                None => self.notices.failed(
                    Topic::Opening,
                    format!(
                        "{} has no number in its name, which an image sequence's frames have",
                        file_name(&path)
                    ),
                ),
            },
            Dialog::ExportVideo => self.export_video(path),
            Dialog::ImportPreset => {
                let job = Job::ImportPreset {
                    path,
                    input: self.source.input().dimensions(),
                    cancel: Arc::new(AtomicBool::new(false)),
                };
                self.start(job, "Reading preset metadata…".into());
            }
            Dialog::LoadPreset => {
                self.bring_file(incoming::Purpose::LoadPreset, incoming::File::Path(path));
            }
            Dialog::SavePreset => {
                match self
                    .config
                    .validate_for(self.source.input().dimensions())
                    .and_then(|()| files::save_preset(&path, &self.config))
                {
                    Ok(()) => {
                        self.status = format!("Saved preset {}", path.display());
                        self.notices.fixed(Topic::Saving);
                    }
                    Err(e) => self
                        .notices
                        .failed(Topic::Saving, format!("Cannot save preset: {e:#}")),
                }
            }
            Dialog::Export => self.export(path, false),
            Dialog::ExportCompared => self.export(path, true),
            Dialog::ContactSheet => self.export_contact_sheet(path),
            Dialog::ColorProfile => self.choose_png_profile(&incoming::File::Path(path)),
            Dialog::Port(host) => match files::save_port(&path, host, &self.config) {
                Ok(()) => {
                    self.status = format!("Exported the {}", host.port_name());
                    self.notices.saved(path);
                    sound::cue(&self.ui_context, sound::Sound::Done);
                }
                Err(e) => self.notices.failed(
                    Topic::Saving,
                    format!("Cannot export {}: {e:#}", host.port_name()),
                ),
            },
        }
    }

    /// The video on screen, exported as the export dialog chose, to `path`.
    fn export_video(&mut self, path: PathBuf) {
        let format = self.export_format;
        let extension = format.extension();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension))
        {
            self.notices.failed(
                Topic::Saving,
                format!("Choose a .{extension} filename for the selected format."),
            );
            return;
        }
        let video = match self.export_source(self.still_seconds) {
            Ok(video) => video,
            Err(e) => {
                self.notices.failed(Topic::Saving, format!("{e:#}"));
                return;
            }
        };
        let config = self.config.clone();
        // The subtitle drawn into the picture is the video's to draw as it is decoded.
        let video = video.with_subtitle(self.export_subtitles.burn);
        let (export, status) = match format {
            ExportFormat::Video(_) => (
                Export::Video {
                    video,
                    options: crtsim_media::Options {
                        keep_subtitles: self.export_subtitles.keep.clone(),
                        ..self.video_options.clone()
                    },
                    config,
                },
                "Exporting video…".into(),
            ),
            ExportFormat::Animation(animation) => (
                Export::Animation {
                    video,
                    options: self.animation_options.clone(),
                    config,
                },
                format!("Exporting {}…", animation.name()),
            ),
            ExportFormat::Sequence => (
                Export::Sequence {
                    video,
                    options: self.video_options.clone(),
                    config,
                },
                "Exporting a PNG for every frame…".into(),
            ),
        };
        self.start_export(export, path, status, Some("Queued for video export"));
    }
}

/// Video files the web app opens: those `crtsim_media::demux` reads.
#[cfg(target_arch = "wasm32")]
const WEB_VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv"];

/// The browser's side of the dialogs. Opening shows the browser's own file picker, which gives a
/// name and bytes; saving shows nothing, since the file is downloaded under the suggested name.
#[cfg(target_arch = "wasm32")]
impl App {
    /// Opens the dialog `request` asks for. Edits are frozen while a picker is open, so its
    /// answer is applied to the settings that were on screen.
    pub(crate) fn ask(&mut self, request: Request, ctx: &egui::Context) {
        self.stop_playback();
        let images = crtsim_core::input::IMAGE_EXTENSIONS;
        // A batch keeps the settings on screen when its files were asked for, and its exports
        // go wherever the browser's downloads do.
        let mut slideshow = false;
        let (kind, extensions, batch) = match request {
            Request::File(kind) => {
                let chooser = kind.chooser(self.export_format);
                if let Some(name) = &chooser.save_as {
                    let file = format!("{name}.{}", chooser.extensions[0]);
                    return self.chosen(kind, PathBuf::from(file));
                }
                // The videos a browser opens are those its container reader knows.
                let extensions = match kind {
                    Dialog::File | Dialog::ImportPreset => [images, WEB_VIDEO_EXTENSIONS].concat(),
                    _ => chooser.extensions,
                };
                (kind, extensions, None)
            }
            Request::Batch {
                settings,
                sources: Some(sources),
            } => return self.add_batch_jobs(&settings, sources, Path::new("")),
            Request::Batch {
                settings,
                sources: None,
            } => (
                Dialog::File,
                [images, WEB_VIDEO_EXTENSIONS].concat(),
                Some(settings),
            ),
            Request::Slideshow => {
                slideshow = true;
                (Dialog::File, [images, WEB_VIDEO_EXTENSIONS].concat(), None)
            }
        };
        self.dialog_open = true;
        let many = batch.is_some() || slideshow || matches!(kind, Dialog::Sequence);
        let send = self.dialog_send.clone();
        let ctx = ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let answer = match crate::web::pick(&extensions, many).await {
                Ok(files) if files.is_empty() => Answer::Cancelled,
                Ok(files) if slideshow => {
                    Answer::Slideshow(files.into_iter().map(handed).collect())
                }
                Ok(files) => match batch {
                    Some(settings) => Answer::Batch {
                        settings,
                        sources: files.into_iter().map(handed).collect(),
                        folder: PathBuf::new(),
                    },
                    None => Answer::Picked { kind, files },
                },
                Err(e) => {
                    web_sys::console::error_1(&format!("{e:#}").into());
                    Answer::Failed
                }
            };
            let _ = send.send(answer);
            ctx.request_repaint();
        });
    }

    /// Files dropped on the page, read as the picker would have given them.
    pub(crate) fn dropped(&mut self, files: Vec<Arc<dyn egui::DroppedFile + Send + Sync>>) {
        let send = self.dialog_send.clone();
        let ctx = self.ui_context.clone();
        self.dialog_open = true;
        wasm_bindgen_futures::spawn_local(async move {
            let mut read = vec![];
            for file in files {
                if let Ok(bytes) = file.bytes_async().await {
                    read.push(project::Embedded {
                        name: file.path().to_string_lossy().into_owned(),
                        contents: crtsim_media::Contents(bytes.into()),
                    });
                }
            }
            let answer = if read.is_empty() {
                Answer::Failed
            } else {
                Answer::Dropped(read)
            };
            let _ = send.send(answer);
            ctx.request_repaint();
        });
    }

    /// Dropped files have been read: one opens, and several images and videos become batch
    /// jobs, as on the desktop.
    fn dropped_files(&mut self, files: Vec<project::Embedded>) {
        let paths = files.iter().map(|file| file.name.clone().into()).collect();
        let named = |path: &Path| {
            files
                .iter()
                .find(|file| Path::new(&file.name) == path)
                .cloned()
        };
        match batch::Dropped::of(paths) {
            batch::Dropped::Nothing => {}
            batch::Dropped::Open(path) => {
                if let Some(file) = named(&path) {
                    let project = path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case(project::EXTENSION));
                    let kind = if project {
                        Dialog::OpenProject
                    } else {
                        Dialog::File
                    };
                    self.picked(kind, vec![file]);
                }
            }
            batch::Dropped::Batch(paths) => {
                let sources = paths.iter().filter_map(|path| named(path)).map(handed);
                self.pick_batch_files(Some(sources.collect()), &self.ui_context.clone());
            }
        }
    }

    /// Applies files the browser handed over.
    fn picked(&mut self, kind: Dialog, mut files: Vec<project::Embedded>) {
        if matches!(kind, Dialog::File | Dialog::Sequence) {
            // Videos and animations open with their frames; the worker tells them apart.
            return self.open_handed(files);
        }
        let Some(project::Embedded { name, contents }) = files.pop() else {
            return;
        };
        let bytes = contents.as_ref().to_vec();
        match kind {
            Dialog::OpenProject => self.open_project_bytes(PathBuf::from(name), &bytes),
            Dialog::Lut | Dialog::LoadPreset | Dialog::ImportPreset => {
                let purpose = match kind {
                    Dialog::Lut => incoming::Purpose::Lut,
                    Dialog::LoadPreset => incoming::Purpose::LoadPreset,
                    _ => incoming::Purpose::ImportPreset,
                };
                self.bring_file(purpose, incoming::File::Bytes { name, bytes });
            }
            Dialog::ColorProfile => self.choose_png_profile(&incoming::File::Bytes { name, bytes }),
            _ => {}
        }
    }

    /// Opens what is pasted into the page from now on, wherever the pointer is.
    pub(crate) fn follow_pastes(&mut self) {
        let (send, ctx) = (self.dialog_send.clone(), self.ui_context.clone());
        crate::web::on_paste(move |files| {
            let _ = send.send(Answer::Picked {
                kind: Dialog::File,
                files,
            });
            ctx.request_repaint();
        });
    }
}

/// A file the browser handed over, for a batch job.
#[cfg(target_arch = "wasm32")]
fn handed(file: project::Embedded) -> batch::File {
    batch::File {
        path: file.name.into(),
        contents: Some(file.contents),
    }
}

impl App {
    /// Brings in `file` for `purpose`, whichever way it came.
    fn bring_file(&mut self, purpose: incoming::Purpose, file: incoming::File) {
        let input = self.source.input().dimensions();
        let brought = incoming::bring(purpose, &file, &self.config, input);
        self.bring_in(brought);
    }

    /// Applies what a file brought, or says why it brought nothing.
    pub(crate) fn bring_in(&mut self, brought: Result<incoming::Brought, String>) {
        match brought {
            Ok(brought) => {
                if let Some(name) = brought.preset_name {
                    self.presets.name = name;
                }
                self.replace_config(brought.config);
                if let Some(options) = brought.options {
                    self.video_options = options;
                }
                self.status = brought.status;
                self.notices.fixed(Topic::Opening);
                // A look brought in, such as one a link opened, is the look chosen.
                self.first_look = false;
            }
            Err(error) => self.notices.failed(Topic::Opening, error),
        }
    }
}
