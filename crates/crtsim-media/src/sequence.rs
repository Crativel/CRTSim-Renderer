//! A picture for every frame: numbered images, as animation tools and FFmpeg write them,
//! opened as a video; and a video's frames written out the same way.
//!
//! A sequence is called by its pattern, such as `walk_%04d.png`, as FFmpeg calls it: the
//! number's place in the name, and how many digits it is padded to. Any one of its files names
//! the whole of it too, through [`Pattern::of_frame`].
use crate::{animated::Origin, jobs::Output, probe::Contents, zip::Zip, Progress};
use anyhow::{ensure, Context, Result};
use crtsim_core::{config, input};
use image::{
    codecs::png::{CompressionType, FilterType, PngEncoder},
    ImageEncoder, RgbaImage,
};
use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
};

/// The still formats a sequence's frames are read from.
const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "bmp", "webp", "gif"];

/// The rate a sequence plays at until another is asked for: its files do not say.
pub const DEFAULT_FPS: f64 = 24.;

/// The names of a sequence's files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    folder: PathBuf,
    /// What comes before the number.
    before: String,
    /// What comes after it, the extension included.
    after: String,
    /// The digits the number is padded to with zeros; 1 for none.
    digits: usize,
}

impl Pattern {
    /// The pattern a path like `walk_%04d.png` or `walk_%d.png` spells, or none if it does not.
    pub fn parse(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        let (before, rest) = name.split_once('%')?;
        let (digits, after) = rest.split_once('d')?;
        let digits = match digits {
            "" => 1,
            _ if digits.starts_with('0') => digits.parse().ok()?,
            _ => return None,
        };
        (1..=12).contains(&digits).then(|| Self {
            folder: path.parent().unwrap_or(Path::new("")).to_owned(),
            before: before.into(),
            after: after.into(),
            digits,
        })
    }

    /// The pattern of the sequence that `frame`, one of its files, belongs to: the last number
    /// in its name counts the frames. None when its name has no number.
    pub fn of_frame(frame: &Path) -> Option<Self> {
        let name = frame.file_name()?.to_str()?;
        let stem = frame.file_stem()?.to_str()?;
        let end = stem.rfind(|c: char| c.is_ascii_digit())? + 1;
        let start = stem[..end]
            .rfind(|c: char| !c.is_ascii_digit())
            .map_or(0, |at| {
                at + stem[at..].chars().next().map_or(1, char::len_utf8)
            });
        let number = &name[start..end];
        Some(Self {
            folder: frame.parent().unwrap_or(Path::new("")).to_owned(),
            before: name[..start].into(),
            after: name[end..].into(),
            digits: if number.starts_with('0') {
                number.len().min(12)
            } else {
                1
            },
        })
    }

    /// The pattern for writing a sequence beside `name`, as `name_%05d.png`, unless `name` is a
    /// pattern already.
    pub fn for_output(name: &Path) -> Self {
        Self::parse(name).unwrap_or_else(|| Self {
            folder: name.parent().unwrap_or(Path::new("")).to_owned(),
            before: format!(
                "{}_",
                name.file_stem().unwrap_or_default().to_string_lossy()
            ),
            after: ".png".into(),
            digits: 5,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The file name of frame `number`.
    pub fn name(&self, number: u64) -> String {
        format!(
            "{}{number:0digits$}{}",
            self.before,
            self.after,
            digits = self.digits
        )
    }

    /// The pattern as a path, which `parse` reads back.
    pub fn path(&self) -> PathBuf {
        let number = match self.digits {
            1 => "%d".to_owned(),
            digits => format!("%0{digits}d"),
        };
        self.folder
            .join(format!("{}{number}{}", self.before, self.after))
    }

    /// The number of the frame a file called `name` is, if it is one of this sequence's.
    fn number(&self, name: &str) -> Option<u64> {
        let digits = name.strip_prefix(&self.before)?.strip_suffix(&self.after)?;
        let ours = !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            // Padded to four digits, frame 1 is 0001 and frame 10000 is five digits long.
            && self.digits <= digits.len()
            && (digits.len() == self.digits || !digits.starts_with('0'));
        ours.then(|| digits.parse().ok())?
    }

    /// The sequence's files, in the order of their numbers. Numbers may be missing.
    pub fn files(&self) -> Result<Vec<PathBuf>> {
        let folder = match self.folder.as_os_str().is_empty() {
            true => Path::new("."),
            false => &self.folder,
        };
        let mut files = BTreeMap::new();
        for entry in std::fs::read_dir(folder)
            .with_context(|| format!("Cannot open the folder {}", folder.display()))?
        {
            let name = entry?.file_name();
            if let Some(number) = name.to_str().and_then(|name| self.number(name)) {
                files.insert(number, self.folder.join(&name));
            }
        }
        Ok(files.into_values().collect())
    }
}

/// Numbered pictures opened as a video. Each file is one frame, in the order of their numbers.
pub struct ImageSequence {
    frames: Vec<(PathBuf, Origin)>,
    /// Every frame's size, which is the first's.
    pub size: (u32, u32),
}

impl fmt::Debug for ImageSequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ImageSequence({} frames)", self.frames.len())
    }
}

impl ImageSequence {
    /// The sequence `pattern` names, on this computer.
    pub fn open(pattern: &Pattern) -> Result<Self> {
        let files = pattern.files()?;
        let extension = Path::new(&pattern.after)
            .extension()
            .or(Path::new(&format!("x{}", pattern.after)).extension())
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        ensure!(
            extension.is_some_and(|e| EXTENSIONS.contains(&e.as_str())),
            "An image sequence is numbered PNG, JPEG, BMP, WebP or GIF files"
        );
        Self::of(
            files
                .into_iter()
                .map(|path| (path.clone(), Origin::Path(path)))
                .collect(),
        )
        .with_context(|| format!("Cannot open {}", pattern.path().display()))
    }

    /// The sequence of `files` a browser handed over, by name and contents, in the order of
    /// the numbers in their names.
    pub fn from_files(mut files: Vec<(PathBuf, Contents)>) -> Result<Self> {
        files.sort_by_cached_key(|(name, _)| natural(&name.to_string_lossy()));
        Self::of(
            files
                .into_iter()
                .map(|(name, contents)| (name, Origin::Bytes(contents)))
                .collect(),
        )
    }

    fn of(frames: Vec<(PathBuf, Origin)>) -> Result<Self> {
        ensure!(!frames.is_empty(), "No numbered pictures were found");
        let size = read(&frames[0])?.dimensions();
        config::validate_size(size)?;
        Ok(Self { frames, size })
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Frame `index`, counting from 0.
    pub fn frame(&self, index: usize) -> Result<RgbaImage> {
        let file = self
            .frames
            .get(index)
            .with_context(|| format!("The sequence has no frame {}", index + 1))?;
        let frame = read(file)?;
        let (width, height) = frame.dimensions();
        ensure!(
            (width, height) == self.size,
            "{} is {width}×{height}, but the sequence is {}×{}",
            file.0.display(),
            self.size.0,
            self.size.1
        );
        Ok(frame)
    }
}

fn read((name, origin): &(PathBuf, Origin)) -> Result<RgbaImage> {
    let decoded = match origin {
        Origin::Path(path) => input::read(path, input::Profiles::Convert),
        Origin::Bytes(contents) => input::read_bytes(contents.as_ref(), input::Profiles::Convert),
    };
    Ok(decoded
        .with_context(|| format!("Cannot read {}", name.display()))?
        .image)
}

/// A name as people order it: `frame 2` before `frame 10`.
pub fn natural(name: &str) -> Vec<(String, u64)> {
    let mut parts = vec![];
    let mut rest = name;
    while !rest.is_empty() {
        let text = rest
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(rest.len());
        let digits = rest[text..]
            .find(|c: char| !c.is_ascii_digit())
            .map_or(rest.len(), |at| text + at);
        parts.push((
            rest[..text].to_lowercase(),
            rest[text..digits].parse().unwrap_or(0),
        ));
        rest = &rest[digits..];
    }
    parts
}

/// `frame` as a PNG, compressed quickly: a sequence is many large files, soon read again.
pub(crate) fn png(frame: &RgbaImage) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    let encoder =
        PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Adaptive);
    encoder.write_image(
        frame.as_raw(),
        frame.width(),
        frame.height(),
        image::ColorType::Rgba8,
    )?;
    Ok(bytes)
}

/// Numbered PNGs in a zip archive, which a browser page downloads as one file.
pub struct Zipped {
    pattern: Pattern,
    zip: Zip,
    count: u64,
}

impl Zipped {
    /// An archive for `output`, a pattern or a name to number after; its files sit in a
    /// folder of the same name.
    pub fn new(output: &Path) -> Self {
        Self {
            pattern: Pattern::for_output(output),
            zip: Zip::default(),
            count: 0,
        }
    }
}

impl Output for Zipped {
    type Made = Vec<u8>;

    async fn frame(&mut self, _pass: u32, frame: RgbaImage) -> Result<()> {
        self.count += 1;
        let folder = self.pattern.before.trim_end_matches(['_', '-', ' ', '.']);
        let folder = if folder.is_empty() { "frames" } else { folder };
        let name = format!("{folder}/{}", self.pattern.name(self.count));
        self.zip.add(&name, &png(&frame)?)
    }

    async fn finish(self, _count: u64, _progress: &dyn Fn(Progress)) -> Result<Vec<u8>> {
        Ok(self.zip.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(level: u8) -> RgbaImage {
        RgbaImage::from_pixel(4, 2, image::Rgba([level, 0, 0, 255]))
    }

    #[test]
    fn a_pattern_is_spelled_as_ffmpeg_spells_it() {
        let pattern = Pattern::parse(Path::new("walk/cat_%04d.png")).unwrap();
        assert_eq!(pattern.name(7), "cat_0007.png");
        assert_eq!(pattern.name(12345), "cat_12345.png");
        assert_eq!(pattern.path(), Path::new("walk/cat_%04d.png"));
        let plain = Pattern::parse(Path::new("%d.png")).unwrap();
        assert_eq!(plain.name(7), "7.png");
        for other in ["cat.png", "100% done.png", "cat_%4d.png", "cat_%s.png"] {
            assert_eq!(Pattern::parse(Path::new(other)), None, "{other}");
        }
    }

    #[test]
    fn any_frame_names_its_whole_sequence_by_its_last_number() {
        let of = |name: &str| Pattern::of_frame(Path::new(name)).map(|p| p.path());
        assert_eq!(of("shot2_0001.png"), Some("shot2_%04d.png".into()));
        assert_eq!(of("a/12.jpg"), Some("a/%d.jpg".into()));
        assert_eq!(of("walk (3) final.png"), Some("walk (%d) final.png".into()));
        assert_eq!(of("é0012.png"), Some("é%04d.png".into()));
        assert_eq!(of("cover.png"), None);
    }

    #[test]
    fn its_files_are_read_in_order_whatever_is_missing_or_beside_them() {
        let dir = tempfile::tempdir().unwrap();
        for (name, level) in [("f_0010.png", 3), ("f_0002.png", 2), ("f_0001.png", 1)] {
            picture(level).save(dir.path().join(name)).unwrap();
        }
        for other in ["f_1.png", "f_0003.txt", "g_0004.png", "f_x.png"] {
            std::fs::write(dir.path().join(other), b"not a frame").unwrap();
        }
        let pattern = Pattern::of_frame(&dir.path().join("f_0002.png")).unwrap();
        let sequence = ImageSequence::open(&pattern).unwrap();
        assert_eq!((sequence.len(), sequence.size), (3, (4, 2)));
        for index in 0..3 {
            let frame = sequence.frame(index).unwrap();
            assert_eq!(frame.get_pixel(0, 0).0[0], index as u8 + 1);
        }
        assert!(sequence.frame(3).is_err());
    }

    #[test]
    fn a_frame_of_another_size_is_named_rather_than_stretched() {
        let dir = tempfile::tempdir().unwrap();
        picture(1).save(dir.path().join("1.png")).unwrap();
        let odd = RgbaImage::new(3, 3);
        odd.save(dir.path().join("2.png")).unwrap();
        let pattern = Pattern::parse(&dir.path().join("%d.png")).unwrap();
        let sequence = ImageSequence::open(&pattern).unwrap();
        let error = sequence.frame(1).unwrap_err().to_string();
        assert!(error.contains("2.png is 3×3"), "{error}");
        let empty = Pattern::parse(&dir.path().join("none_%d.png")).unwrap();
        assert!(ImageSequence::open(&empty).is_err());
    }

    #[test]
    fn files_from_a_browser_are_ordered_by_number_not_by_letter() {
        let mut names = ["f10.png", "f9.png", "F1.png", "e2.png"];
        names.sort_by_key(|name| natural(name));
        assert_eq!(names, ["e2.png", "F1.png", "f9.png", "f10.png"]);
    }

    #[test]
    fn an_output_is_numbered_after_its_name() {
        let out = Pattern::for_output(Path::new("out/clip.png"));
        assert_eq!(out.path(), Path::new("out/clip_%05d.png"));
        let asked = Pattern::for_output(Path::new("out/%03d.png"));
        assert_eq!(asked.name(1), "001.png");
    }
}
