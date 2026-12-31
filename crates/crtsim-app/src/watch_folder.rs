//! A watched folder: what is saved into it is rendered as it lands, with the look on screen at
//! that moment, into a folder named `crt` inside it. Each becomes a batch job, and saving a file
//! again renders it again over the picture made before.
use crate::*;

/// How long between looks at the folder, in which a file being saved has to stay the same.
const LOOK: Duration = Duration::from_secs(1);

pub struct WatchedFolder {
    watch: crtsim_media::Watch,
    looked: Instant,
    /// Why the last look failed, said once.
    failing: bool,
}

/// Where a watched `folder`'s renders go.
fn renders(folder: &Path) -> PathBuf {
    folder.join("crt")
}

impl App {
    /// Watches `folder` from now on, in place of any watched before.
    pub(crate) fn watch_folder(&mut self, folder: &Path) {
        let started = crtsim_media::Watch::new(folder).and_then(|watch| {
            std::fs::create_dir_all(renders(folder))?;
            Ok(watch)
        });
        match started {
            Ok(watch) => {
                self.watched_folder = Some(WatchedFolder {
                    watch,
                    looked: Instant::now(),
                    failing: false,
                });
                self.show_queue = true;
                self.status = format!("Watching {}", folder.display());
            }
            Err(e) => self
                .notices
                .failed(Topic::Opening, format!("Cannot watch the folder: {e:#}")),
        }
    }

    /// Looks at the watched folder when it is time, and queues what was saved there.
    pub(crate) fn look_in_folder(&mut self, ctx: &egui::Context) {
        let Some(watched) = &mut self.watched_folder else {
            return;
        };
        ctx.request_repaint_after(LOOK);
        if watched.looked.elapsed() < LOOK {
            return;
        }
        watched.looked = Instant::now();
        let files = match watched.watch.look() {
            Ok(files) => files,
            Err(e) => {
                if !std::mem::replace(&mut watched.failing, true) {
                    self.notices.failed(Topic::Opening, format!("{e:#}"));
                }
                return;
            }
        };
        watched.failing = false;
        if files.is_empty() {
            return;
        }
        let folder = renders(watched.watch.folder());
        for file in files {
            self.queue
                .add_watched(file, &folder, &self.config, &self.video_options);
        }
        self.queue.set_running(true);
        self.save_session();
    }

    /// The watched folder's line in the batch queue's window.
    pub(crate) fn watched_folder_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            let Some(watched) = &self.watched_folder else {
                if ui
                    .add_enabled(!self.modal_open(), egui::Button::new("Watch a folder…"))
                    .on_hover_text(
                        "Renders each picture or video you save into a folder as it lands, with \
                         the look on screen at that moment. Draw in your own program and see \
                         every save through the CRT.",
                    )
                    .clicked()
                {
                    self.ask(dialogs::Request::WatchFolder, ctx);
                }
                return;
            };
            chrome::on_air(ui);
            let folder = watched.watch.folder();
            ui.label(format!("Watching {}", folder.display()))
                .on_hover_text(format!(
                    "Renders go to {}, with the look on screen as each file is saved. Saving a \
                     file again renders it again.",
                    renders(folder).display()
                ));
            if ui.button("Stop watching").clicked() {
                self.watched_folder = None;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_saved_there_is_rendered_with_the_look_on_screen() {
        let ctx = egui::Context::default();
        let mut app = App::new(
            &ctx,
            worker::Gpu::Own(wgpu::Backends::PRIMARY),
            Ok(app_data::Store::temporary()),
            None,
            Some(Smoke::new("unused-smoke.png".into())),
        );
        let folder = tempfile::tempdir().unwrap();
        app.watch_folder(folder.path());
        let look = |app: &mut App| {
            for _ in 0..2 {
                app.watched_folder.as_mut().unwrap().looked = Instant::now() - LOOK;
                app.look_in_folder(&ctx);
            }
        };
        std::fs::write(folder.path().join("sprite.png"), b"one").unwrap();
        app.config.bloom = 0.3;
        look(&mut app);
        let items = app.queue.items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].config.bloom, 0.3);
        assert_eq!(items[0].output, folder.path().join("crt/sprite-crt.png"));
        assert!(app.queue.running());
        // Rendered, then saved again: the same job over the same picture, with the look now.
        assert!(app.queue.next().is_some());
        std::fs::write(app.queue.items()[0].output.clone(), b"rendered").unwrap();
        app.queue.finished(&Ok("sprite-crt.png".into()), false);
        std::fs::write(folder.path().join("sprite.png"), b"another").unwrap();
        app.config.bloom = 0.6;
        look(&mut app);
        assert_eq!(app.queue.items().len(), 1);
        let again = app.queue.next().expect("rendered over the last");
        assert_eq!(again.config.bloom, 0.6);
    }
}
