//! How large a picture on screen is rendered: no larger than the preview quality allows while
//! editing, or, with the interface hidden, exactly as large as the screen shows it, so the mask
//! is drawn pixel for pixel. The signal, and so the look, stays the settings' own.
use anyhow::Result;
use crtsim_core::config::Config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    /// The settings' output, its longer side at most this many pixels.
    Most(Option<u32>),
    /// The settings' output shape, as large as fits in this many pixels.
    Within(u32, u32),
}

impl Sizing {
    /// `config` with its output sized for the screen, for an input `input` pixels large.
    pub fn of(self, config: &Config, input: (u32, u32)) -> Result<Config> {
        match self {
            Self::Most(side) => config.with_max_output_side(input, side),
            Self::Within(across, down) => {
                config.validate_for(input)?;
                let (width, height) = config.output_size(input)?;
                let (width, height) = (f64::from(width), f64::from(height));
                let scale = (f64::from(across) / width).min(f64::from(down) / height);
                let side = |pixels: f64| (pixels * scale).round().max(1.) as u32;
                let mut sized = config.clone();
                sized.output = format!("{}x{}", side(width), side(height));
                Ok(sized)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_screen_is_filled_as_far_as_the_pictures_shape_allows() {
        let mut config = Config::general();
        let input = (256, 224);
        let sized = |config: &Config, screen: (u32, u32)| {
            let sized = Sizing::Within(screen.0, screen.1)
                .of(config, input)
                .unwrap();
            assert_eq!(
                sized.signal_size(input).unwrap(),
                config.signal_size(input).unwrap()
            );
            sized.output_size(input).unwrap()
        };
        config.output = "1280x960".into();
        assert_eq!(sized(&config, (3840, 2160)), (2880, 2160), "larger");
        assert_eq!(
            sized(&config, (1080, 1920)),
            (1080, 810),
            "a portrait screen"
        );
        config.output = "4k".into();
        assert_eq!(sized(&config, (1920, 1080)), (1920, 1080), "smaller");
    }
}
