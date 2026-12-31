//! A folder watched for pictures and videos saved into it, so each is rendered as it lands. It
//! is looked at now and then rather than through the system's own notices, which network
//! folders and some editors' ways of saving do not give.
use anyhow::{Context, Result};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// A file as it last was: its size and when it was written.
type Stamp = (u64, Option<SystemTime>);

struct Seen {
    stamp: Stamp,
    /// Handed over, or there from the start.
    done: bool,
}

pub struct Watch {
    folder: PathBuf,
    seen: HashMap<PathBuf, Seen>,
}

impl Watch {
    /// Watches `folder`, not the folders in it. What is there already is left alone until it is
    /// saved again.
    pub fn new(folder: &Path) -> Result<Self> {
        let mut watch = Self {
            folder: folder.to_owned(),
            seen: HashMap::new(),
        };
        for (path, stamp) in watch.files()? {
            watch.seen.insert(path, Seen { stamp, done: true });
        }
        Ok(watch)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The files new or saved again since the last look that have finished being written, by
    /// name: a file is finished once two looks running find it the same, so call this about
    /// once a second. An error if the folder cannot be read, as when its drive is unplugged;
    /// looking again later goes on where it was.
    pub fn look(&mut self) -> Result<Vec<PathBuf>> {
        let files = self.files()?;
        let mut ready = vec![];
        self.seen.retain(|path, _| files.contains_key(path));
        for (path, stamp) in files {
            match self.seen.get_mut(&path) {
                Some(seen) if seen.stamp == stamp => {
                    // A program may make the file first and fill it later.
                    if !seen.done && stamp.0 > 0 {
                        seen.done = true;
                        ready.push(path);
                    }
                }
                _ => {
                    self.seen.insert(path, Seen { stamp, done: false });
                }
            }
        }
        ready.sort();
        Ok(ready)
    }

    /// The pictures and videos in the folder now.
    fn files(&self) -> Result<HashMap<PathBuf, Stamp>> {
        let entries = fs::read_dir(&self.folder)
            .with_context(|| format!("Cannot look in {}", self.folder.display()))?;
        Ok(entries
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                // Followed, where it is a link; gone again, where it was a passing file.
                let file = fs::metadata(&path).ok()?;
                (file.is_file() && opens(&path)).then(|| (path, (file.len(), file.modified().ok())))
            })
            .collect())
    }
}

/// Whether `path` is named as a picture or a video. Programs save to hidden names first.
fn opens(path: &Path) -> bool {
    let hidden = path
        .file_name()
        .is_none_or(|name| name.to_string_lossy().starts_with('.'));
    let known = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        let e = e.to_ascii_lowercase();
        crtsim_core::input::IMAGE_EXTENSIONS.contains(&e.as_str())
            || crate::VIDEO_EXTENSIONS.contains(&e.as_str())
    });
    known && !hidden
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(paths: Vec<PathBuf>) -> Vec<String> {
        paths
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_file_is_handed_over_once_it_has_stopped_growing_and_again_when_saved_again() {
        let folder = tempfile::tempdir().unwrap();
        let save = |name: &str, bytes: &[u8]| fs::write(folder.path().join(name), bytes).unwrap();
        save("before.png", b"old");
        let mut watch = Watch::new(folder.path()).unwrap();
        assert!(names(watch.look().unwrap()).is_empty());
        save("new.png", b"");
        save("notes.txt", b"not a picture");
        save(".new.png.part.png", b"hidden");
        assert!(watch.look().unwrap().is_empty());
        assert!(watch.look().unwrap().is_empty(), "still empty");
        save("new.png", b"half");
        assert!(watch.look().unwrap().is_empty(), "just written");
        save("new.png", b"half and half");
        assert!(watch.look().unwrap().is_empty(), "still growing");
        assert_eq!(names(watch.look().unwrap()), ["new.png"]);
        assert!(watch.look().unwrap().is_empty(), "only once");
        save("new.png", b"drawn over");
        save("before.png", b"drawn over");
        assert!(watch.look().unwrap().is_empty());
        assert_eq!(names(watch.look().unwrap()), ["before.png", "new.png"]);
    }

    #[test]
    fn a_folder_that_goes_away_and_comes_back_goes_on() {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("art");
        assert!(Watch::new(&folder).is_err());
        fs::create_dir(&folder).unwrap();
        let mut watch = Watch::new(&folder).unwrap();
        fs::remove_dir(&folder).unwrap();
        assert!(watch.look().is_err());
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("a.gif"), b"GIF").unwrap();
        assert!(watch.look().unwrap().is_empty());
        assert_eq!(names(watch.look().unwrap()), ["a.gif"]);
    }
}
