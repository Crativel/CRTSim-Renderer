//! What an export adds around a clip: Super Win the Game's two transitions, to open and close
//! it with, and a divider that crosses from the original picture to the CRT's.
//!
//! None of it is part of the CRT. The game wipes its door across the picture before the CRT
//! sees it, so the wipe glows, blurs and curves as everything on the screen does; it fades its
//! title after the CRT, bezel and all. Both are done here where the game does them. Everything
//! depends only on which frame it is, so a format whose frames are rendered twice gets the same
//! ones both times.
use crtsim_core::config::Filter;
use image::{imageops, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

/// How a clip opens or closes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Transition {
    /// Nothing: the clip starts or stops.
    #[default]
    Cut,
    /// The game's door: black sliding over the picture, or off it, in a quarter of a second,
    /// on the screen, so the CRT draws it.
    Door,
    /// The game's title fade: the finished picture, bezel and all, coming up from black or going
    /// down to it over a second and a half, eased at both ends.
    Fade,
}

impl Transition {
    pub const ALL: [Self; 3] = [Self::Cut, Self::Door, Self::Fade];

    /// How long it lasts, in seconds, in a clip with room for it.
    pub fn seconds(self) -> f64 {
        match self {
            Self::Cut => 0.,
            Self::Door => 0.25,
            Self::Fade => 1.5,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Door => "Door wipe",
            Self::Fade => "Title fade",
        }
    }
}

/// How an export shows the original beside the CRT, original on the left of a divider.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reveal {
    /// The CRT alone.
    #[default]
    Off,
    /// The original first, then the divider crosses once and leaves the CRT.
    Once,
    /// The divider crossing there and back for as long as the clip lasts, ending where it
    /// started, so a looping clip has no seam.
    BackAndForth,
    /// Half and half throughout.
    Halves,
}

impl Reveal {
    pub const ALL: [Self; 4] = [Self::Off, Self::Once, Self::BackAndForth, Self::Halves];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Once => "Sweep once",
            Self::BackAndForth => "Sweep there and back",
            Self::Halves => "Half and half",
        }
    }

    /// How much of the picture, from the left, is still the original `time` seconds into a
    /// clip of `length`: 1 all of it, 0 none.
    pub fn original(self, time: f64, length: f64) -> f64 {
        match self {
            Self::Off => 0.,
            Self::Halves => 0.5,
            Self::Once => {
                // A moment to see the original, then an unhurried crossing, both shorter in a
                // clip too short for them.
                let hold = (length * 0.2).min(1.);
                let crossing = (length * 0.5).min(3.);
                1. - smoothstep((time - hold) / crossing.max(1e-6))
            }
            Self::BackAndForth => {
                // About six seconds there and back, a whole number of times.
                let trips = (length / 6.).round().max(1.);
                let turn = (time / length.max(1e-6) * trips).fract();
                let wave = 0.5 + 0.5 * (turn * std::f64::consts::TAU).cos();
                // Eased again, so it rests a while at each side.
                smoothstep(wave)
            }
        }
    }
}

/// What an export adds around a clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipEffects {
    /// How the clip opens.
    pub intro: Transition,
    /// How it closes.
    pub outro: Transition,
    /// The original beside the CRT.
    pub reveal: Reveal,
}

impl ClipEffects {
    /// Whether there are none, so files written without them read as they always have.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// What frame `index` of `count`, at `fps`, has done to it.
    pub(crate) fn at(&self, index: u64, count: u64, fps: f64) -> Frame {
        let (time, length) = (index as f64 / fps, count as f64 / fps);
        // Two transitions share a clip too short for both.
        let room = |transition: Transition| transition.seconds().min(length / 2.);
        // How far in from each end this frame is, over that end's transition: 0 at the clip's
        // first or last frame, 1 past the transition.
        let through = |transition: Transition, seconds: f64| match room(transition) {
            room if room > 0. => (seconds / room).clamp(0., 1.),
            _ => 1.,
        };
        let opened = through(self.intro, time);
        let left = through(self.outro, (count.saturating_sub(index + 1)) as f64 / fps);
        let mut frame = Frame {
            door: None,
            light: 1.,
            original: self.reveal.original(time, length),
        };
        match self.intro {
            Transition::Cut => {}
            Transition::Door if opened < 1. => frame.door = Some((opened, 1.)),
            Transition::Door => {}
            Transition::Fade => frame.light *= smoothstep(opened),
        }
        match self.outro {
            Transition::Cut => {}
            Transition::Door if left < 1. => frame.door = Some((0., 1. - left)),
            Transition::Door => {}
            Transition::Fade => frame.light *= smoothstep(left),
        }
        frame
    }
}

/// `x` eased from 0 to 1, as the game eases its fade.
fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// What is done to one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    /// The part of the picture the door covers, from and to, across its width from 0 to 1.
    door: Option<(f64, f64)>,
    /// What the finished picture is multiplied by.
    light: f64,
    /// How much of the finished picture, from the left, is the original.
    original: f64,
}

impl Frame {
    /// Draws what goes over the picture before the CRT.
    pub fn before(&self, frame: &mut RgbaImage) {
        let Some((from, to)) = self.door else {
            return;
        };
        let (width, height) = frame.dimensions();
        let column = |share: f64| (share * f64::from(width)).round() as u32;
        for y in 0..height {
            for x in column(from)..column(to).min(width) {
                frame.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
    }

    /// Finishes the CRT's picture: the original it was made from left of the divider, resized
    /// by `filter` to fit, and the fade over both.
    pub fn after(&self, finished: &mut RgbaImage, original: &RgbaImage, filter: Filter) {
        let (width, height) = finished.dimensions();
        let divider = (self.original * f64::from(width)).round() as u32;
        if divider > 0 {
            let shown = fitted(original, (width, height), filter);
            let part = imageops::crop_imm(&shown, 0, 0, divider, height).to_image();
            imageops::replace(finished, &part, 0, 0);
            if divider < width {
                // The divider, as wide in a small clip as in a large one.
                let half = (width / 640).max(1);
                for x in divider.saturating_sub(half)..(divider + half).min(width) {
                    for y in 0..height {
                        finished.put_pixel(x, y, Rgba([255; 4]));
                    }
                }
            }
        }
        if self.light < 1. {
            let levels: Vec<u8> = (0..=255u8)
                .map(|level| (f64::from(level) * self.light).round() as u8)
                .collect();
            for Rgba([r, g, b, _]) in finished.pixels_mut() {
                for channel in [r, g, b] {
                    *channel = levels[usize::from(*channel)];
                }
            }
        }
    }
}

/// A still's before and after: `original` left of a divider down the middle of `finished`, the
/// CRT's picture of it.
pub fn before_and_after(finished: &mut RgbaImage, original: &RgbaImage, filter: Filter) {
    let halves = Frame {
        door: None,
        light: 1.,
        original: Reveal::Halves.original(0., 1.),
    };
    halves.after(finished, original, filter);
}

/// `original` as large as fits in `size`, in the middle of black.
fn fitted(original: &RgbaImage, size: (u32, u32), filter: Filter) -> RgbaImage {
    let (width, height) = original.dimensions();
    let scale = (f64::from(size.0) / f64::from(width)).min(f64::from(size.1) / f64::from(height));
    let fit = |side: u32, most: u32| ((f64::from(side) * scale).round() as u32).clamp(1, most);
    let (w, h) = (fit(width, size.0), fit(height, size.1));
    let filter = match filter {
        // Pixel art keeps its pixels, but shrunk it would lose some.
        Filter::Nearest if scale >= 1. => imageops::FilterType::Nearest,
        _ => imageops::FilterType::Triangle,
    };
    let mut resized = imageops::resize(original, w, h, filter);
    for Rgba([r, g, b, a]) in resized.pixels_mut() {
        // Over black, as the CRT shows it.
        for channel in [r, g, b] {
            *channel = (u16::from(*channel) * u16::from(*a) / 255) as u8;
        }
        *a = 255;
    }
    let mut canvas = RgbaImage::from_pixel(size.0, size.1, Rgba([0, 0, 0, 255]));
    imageops::replace(
        &mut canvas,
        &resized,
        i64::from((size.0 - w) / 2),
        i64::from((size.1 - h) / 2),
    );
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Rgba<u8> = Rgba([255; 4]);
    const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);

    fn row(frame: Frame) -> Vec<bool> {
        let mut picture = RgbaImage::from_pixel(8, 1, WHITE);
        frame.before(&mut picture);
        picture.pixels().map(|pixel| *pixel == BLACK).collect()
    }

    #[test]
    fn nothing_is_added_unless_asked_for() {
        let none = ClipEffects::default();
        assert!(none.is_none());
        for index in [0, 30, 59] {
            let frame = none.at(index, 60, 60.);
            assert_eq!((frame.door, frame.light, frame.original), (None, 1., 0.));
        }
    }

    #[test]
    fn the_door_slides_off_the_first_quarter_second_and_over_the_last() {
        let doors = ClipEffects {
            intro: Transition::Door,
            outro: Transition::Door,
            ..Default::default()
        };
        let at = |index| row(doors.at(index, 120, 60.));
        assert_eq!(at(0), [true; 8], "it starts shut");
        // Halfway through the quarter second its left half is clear, as it moves right.
        assert_eq!(at(8)[..4], [false; 4]);
        assert_eq!(at(8)[5..], [true; 3]);
        assert_eq!(at(15), [false; 8]);
        assert_eq!(at(60), [false; 8]);
        assert_eq!(at(111)[..4], [true; 4], "it closes from the left");
        assert!(!at(111)[7]);
        assert_eq!(at(119), [true; 8], "and ends shut");
    }

    #[test]
    fn the_fade_darkens_the_finished_picture_and_lasts_a_second_and_a_half() {
        let fades = ClipEffects {
            intro: Transition::Fade,
            outro: Transition::Fade,
            ..Default::default()
        };
        let light = |index| {
            let mut finished = RgbaImage::from_pixel(1, 1, Rgba([200, 100, 0, 255]));
            fades
                .at(index, 600, 60.)
                .after(&mut finished, &RgbaImage::new(1, 1), Filter::Nearest);
            finished.get_pixel(0, 0).0
        };
        assert_eq!(light(0), [0, 0, 0, 255]);
        assert_eq!(light(45), [100, 50, 0, 255], "half lit halfway");
        assert_eq!(light(90), [200, 100, 0, 255]);
        assert_eq!(light(599), [0, 0, 0, 255]);
        // A second's clip has half a second for each.
        assert_eq!(fades.at(30, 60, 60.).light, smoothstep(29. / 30.));
    }

    #[test]
    fn the_original_gives_way_to_the_crt_once_or_there_and_back() {
        let once = |time| Reveal::Once.original(time, 10.);
        assert_eq!((once(0.), once(1.), once(4.), once(10.)), (1., 1., 0., 0.));
        assert!((once(2.5) - 0.5).abs() < 1e-9);
        let back = |time| Reveal::BackAndForth.original(time, 12.);
        assert!(back(0.) > 0.999 && back(3.) < 0.001 && back(6.) > 0.999);
        assert!((back(0.1) - back(11.9)).abs() < 1e-9, "it ends as it began");
        // A short clip still sees both sides.
        assert_eq!(Reveal::Once.original(0.8, 1.), 0.);
    }

    #[test]
    fn the_original_is_left_of_the_divider_and_the_crt_right_of_it() {
        let half = ClipEffects {
            reveal: Reveal::Halves,
            ..Default::default()
        };
        let red = Rgba([255, 0, 0, 255]);
        let blue = Rgba([0, 0, 255, 255]);
        let mut finished = RgbaImage::from_pixel(16, 8, blue);
        let original = RgbaImage::from_pixel(4, 4, red);
        half.at(0, 1, 1.)
            .after(&mut finished, &original, Filter::Nearest);
        // A square picture in a wide output has black beside it, as in the app's Compare.
        assert_eq!(*finished.get_pixel(0, 4), BLACK);
        assert_eq!(*finished.get_pixel(5, 4), red);
        assert_eq!(*finished.get_pixel(8, 4), WHITE, "the divider");
        assert_eq!(*finished.get_pixel(12, 4), blue);
    }

    #[test]
    fn effects_are_saved_by_name() {
        let effects = ClipEffects {
            intro: Transition::Door,
            outro: Transition::Fade,
            reveal: Reveal::BackAndForth,
        };
        let json = serde_json::to_string(&effects).unwrap();
        assert_eq!(
            json,
            r#"{"intro":"door","outro":"fade","reveal":"back-and-forth"}"#
        );
        assert_eq!(serde_json::from_str::<ClipEffects>(&json).unwrap(), effects);
    }
}
