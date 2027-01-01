//! The interface's themes: for each, its colours, its lettering, how it draws plates and meters,
//! the scenery behind the picture and the light its lit parts give. A theme changes the
//! interface alone, never the picture or an export.
use crate::{
    chrome::Plate,
    meter::Skin,
    player::{Finish, Shell},
    scene::Scene,
};
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Theme {
    #[default]
    Wired,
    BacklitCel,
    SkyDiary,
    PaperLight,
    CrtDark,
    LunaBlue,
    ClassicPlatinum,
}

/// How a theme looks.
pub struct Look {
    pub dark: bool,
    pub panel: Color32,
    pub window: Color32,
    /// Plates and code, a step from the panel.
    pub plate: Color32,
    /// Wells, fields and the numbers in them.
    pub well: Color32,
    pub button: Color32,
    pub hovered: Color32,
    pub pressed: Color32,
    pub text: Color32,
    pub border: Color32,
    pub link: Color32,
    /// What is chosen or lit.
    pub accent: Color32,
    /// The toolbar's top and bottom.
    pub bar: [Color32; 2],
    pub light: Light,
    /// Around the picture, always dark, so that the CRT's own light is judged against the same
    /// ground in every theme.
    pub surround: Surround,
    /// How round buttons and windows are.
    pub corner: u8,
    pub plates: Plate,
    pub meter: Skin,
    pub scene: Scene,
    /// The player the picture is shown in.
    pub shell: Shell,
}

impl Look {
    /// Behind what is chosen, with text over it.
    fn chosen(&self) -> Color32 {
        if self.dark {
            self.pressed
        } else {
            self.accent
        }
    }
}

/// The light a theme's lit parts give (see `crate::light`).
pub struct Light {
    /// The middle of what is lit, near white on a dark theme.
    pub core: Color32,
    /// What bleeds out of it.
    pub halo: Color32,
    /// A second lamp's colour, for what differs and for the scenery.
    pub second: Color32,
    /// How much light there is, from none, for a theme of plain paint, to 1.
    pub strength: f32,
}

/// The colours around the picture.
pub struct Surround {
    pub fill: Color32,
    pub well: Color32,
    pub button: Color32,
    pub hovered: Color32,
    pub border: Color32,
    pub text: Color32,
    pub chosen: Color32,
}

/// Late-night violet and the pale cyan of a terminal left on, with red pooled in the shadows.
static WIRED: Look = Look {
    dark: true,
    panel: hex(0x1f1633),
    window: hex(0x291d42),
    plate: hex(0x2c2149),
    well: hex(0x120b20),
    button: hex(0x3a2c5a),
    hovered: hex(0x4c3a72),
    pressed: hex(0x1d5a60),
    text: hex(0xece4da),
    border: hex(0x6b578f),
    link: hex(0x8ff0e0),
    accent: hex(0x6fe8d8),
    bar: [hex(0x140c24), hex(0x2a1d45)],
    light: Light {
        core: hex(0xf0fffb),
        halo: hex(0x46dccb),
        second: hex(0xff4866),
        strength: 1.,
    },
    surround: Surround {
        fill: hex(0x0f0919),
        well: hex(0x0b0613),
        button: hex(0x2c2048),
        hovered: hex(0x3d2e60),
        border: hex(0x5f4b83),
        text: hex(0xe4dcea),
        chosen: hex(0x1b6563),
    },
    corner: 2,
    plates: Plate::Blotched,
    meter: Skin::Filament,
    scene: Scene::PowerLines,
    shell: Shell {
        finish: Finish::Smoked,
        body: [hex(0x3d3059), hex(0x160f25)],
        edge: hex(0x06030b),
        name: hex(0xe9e2f2),
        glass: hex(0x04110f),
        lit: hex(0x6fe8d8),
        corner: 5.,
    },
};

/// A painted ultramarine night with pink and gold light shone through it.
static BACKLIT_CEL: Look = Look {
    dark: true,
    panel: hex(0x18225c),
    window: hex(0x1e2b6e),
    plate: hex(0x243381),
    well: hex(0x0c123c),
    button: hex(0x30419c),
    hovered: hex(0x4355b8),
    pressed: hex(0x8f3569),
    text: hex(0xfff3e2),
    border: hex(0x6577d6),
    link: hex(0xffc98a),
    accent: hex(0xff8bb0),
    bar: [hex(0x2a3a96), hex(0x18225c)],
    light: Light {
        core: hex(0xfff8ec),
        halo: hex(0xff5c96),
        second: hex(0xffc24d),
        strength: 1.,
    },
    surround: Surround {
        fill: hex(0x0a1036),
        well: hex(0x070b26),
        button: hex(0x27357f),
        hovered: hex(0x384aa3),
        border: hex(0x5768c4),
        text: hex(0xfdf0e4),
        chosen: hex(0x8f3569),
    },
    corner: 5,
    plates: Plate::Inked,
    meter: Skin::Backlit,
    scene: Scene::NightSea,
    shell: Shell {
        finish: Finish::Gloss,
        body: [hex(0x4a5bd0), hex(0x1a2678)],
        edge: hex(0x060a26),
        name: hex(0xfff3e2),
        glass: hex(0x200a1c),
        lit: hex(0xffa3c1),
        corner: 15.,
    },
};

static SKY_DIARY: Look = Look {
    dark: false,
    panel: hex(0xa9c4dc),
    window: hex(0xcadded),
    plate: hex(0xb8cfe4),
    well: hex(0xe1ebf5),
    button: hex(0xc5d7ea),
    hovered: hex(0xe9cce3),
    pressed: hex(0xd8aacc),
    text: hex(0x1b314d),
    border: hex(0x6085ae),
    link: hex(0x1d5c96),
    accent: hex(0xef74a6),
    bar: [hex(0xe1ebf5), hex(0xa9c4dc)],
    light: Light {
        core: hex(0xffffff),
        halo: hex(0xef74a6),
        second: hex(0xffb840),
        strength: 0.5,
    },
    surround: Surround {
        fill: hex(0x102337),
        well: hex(0x0c1d2f),
        button: hex(0x274c71),
        hovered: hex(0x34618c),
        border: hex(0x537ea8),
        text: hex(0xdce9f6),
        chosen: hex(0x8b4e70),
    },
    corner: 7,
    plates: Plate::Soft,
    meter: Skin::Pill,
    scene: Scene::Clouds,
    shell: Shell {
        finish: Finish::Gloss,
        body: [hex(0xdbe8f5), hex(0x8fb0d2)],
        edge: hex(0x2f5580),
        name: hex(0x1b314d),
        glass: hex(0xd3e4da),
        lit: hex(0x20453a),
        corner: 17.,
    },
};

/// An animator's layout sheet: white paper, pencil, and the red and blue of corrections.
static PAPER_LIGHT: Look = Look {
    dark: false,
    panel: hex(0xe9ecee),
    window: hex(0xfafbfb),
    plate: hex(0xf6f8f9),
    well: hex(0xffffff),
    button: hex(0xe0e7ec),
    hovered: hex(0xcfe3f1),
    pressed: hex(0xb2d3ea),
    text: hex(0x262b31),
    border: hex(0x93a9b8),
    link: hex(0x1f5f94),
    accent: hex(0x5aa7d6),
    bar: [hex(0xffffff), hex(0xe2e8ec)],
    light: Light {
        core: hex(0xffffff),
        halo: hex(0x5aa7d6),
        second: hex(0xe2483d),
        strength: 0.,
    },
    surround: Surround {
        fill: hex(0x21262c),
        well: hex(0x171b20),
        button: hex(0x3a444e),
        hovered: hex(0x4b5966),
        border: hex(0x65788a),
        text: hex(0xe8edf1),
        chosen: hex(0x2f6a93),
    },
    corner: 1,
    plates: Plate::Taped,
    meter: Skin::Flat,
    scene: Scene::LayoutSheet,
    shell: Shell {
        finish: Finish::Card,
        body: [hex(0xfafbfb), hex(0xdde4e8)],
        edge: hex(0x65788a),
        name: hex(0x262b31),
        glass: hex(0xffffff),
        lit: hex(0x1f5f94),
        corner: 3.,
    },
};

static CRT_DARK: Look = Look {
    dark: true,
    panel: hex(0x16191d),
    window: hex(0x1d2126),
    plate: hex(0x24292e),
    well: hex(0x0c0e11),
    button: hex(0x2f363b),
    hovered: hex(0x39463f),
    pressed: hex(0x2d5c43),
    text: hex(0xe0e8e4),
    border: hex(0x4c5854),
    link: hex(0x70daa7),
    accent: hex(0x64e09a),
    bar: [hex(0x2b3136), hex(0x16191d)],
    light: Light {
        core: hex(0xeafff2),
        halo: hex(0x3fd883),
        second: hex(0xffb840),
        strength: 0.8,
    },
    surround: Surround {
        fill: hex(0x0b0f0d),
        well: hex(0x070a08),
        button: hex(0x26302b),
        hovered: hex(0x344239),
        border: hex(0x4b5d54),
        text: hex(0xdcebe2),
        chosen: hex(0x245a3e),
    },
    corner: 3,
    plates: Plate::Screwed,
    meter: Skin::Led,
    scene: Scene::Waveform,
    shell: Shell {
        finish: Finish::Brushed,
        body: [hex(0x3b4145), hex(0x14171a)],
        edge: hex(0x030404),
        name: hex(0xdcebe2),
        glass: hex(0x03130a),
        lit: hex(0x64e09a),
        corner: 4.,
    },
};

static LUNA_BLUE: Look = Look {
    dark: false,
    panel: hex(0xe6ebd9),
    window: hex(0xf8f6e8),
    plate: hex(0xf2f3e4),
    well: hex(0xfffff8),
    button: hex(0xdde2c9),
    hovered: hex(0xc6d8f1),
    pressed: hex(0x88b0e5),
    text: hex(0x1b2a45),
    border: hex(0x3e66a6),
    link: hex(0x184ba0),
    accent: hex(0x6fa0ea),
    bar: [hex(0xc3d8fd), hex(0x7da6ee)],
    light: Light {
        core: hex(0xffffff),
        halo: hex(0x5b8fe0),
        second: hex(0xf08a1c),
        strength: 0.35,
    },
    surround: Surround {
        fill: hex(0x0d2350),
        well: hex(0x091838),
        button: hex(0x234f96),
        hovered: hex(0x2f63b5),
        border: hex(0x5b86cc),
        text: hex(0xe6effd),
        chosen: hex(0x2d7a35),
    },
    corner: 4,
    plates: Plate::Glossy,
    meter: Skin::Glossy,
    scene: Scene::Hill,
    shell: Shell {
        finish: Finish::Gloss,
        body: [hex(0x2f66cf), hex(0x143b98)],
        edge: hex(0x071f56),
        name: hex(0xffffff),
        glass: hex(0x07180c),
        lit: hex(0x92f58c),
        corner: 11.,
    },
};

static CLASSIC_PLATINUM: Look = Look {
    dark: false,
    panel: hex(0xd7d8dd),
    window: hex(0xededf0),
    plate: hex(0xdfe0e5),
    well: hex(0xfcfcfc),
    button: hex(0xcdcfd5),
    hovered: hex(0xbdc2d3),
    pressed: hex(0x9da4c1),
    text: hex(0x19191f),
    border: hex(0x777985),
    link: hex(0x49438b),
    accent: hex(0x9a95d2),
    bar: [hex(0xf0f0f3), hex(0xc6c7ce)],
    light: Light {
        core: hex(0xffffff),
        halo: hex(0x8f8ac8),
        second: hex(0xd9912a),
        strength: 0.,
    },
    surround: Surround {
        fill: hex(0x2b2b45),
        well: hex(0x1c1c30),
        button: hex(0x47476b),
        hovered: hex(0x58588a),
        border: hex(0x7a7aa6),
        text: hex(0xededf5),
        chosen: hex(0x5c55a0),
    },
    corner: 3,
    plates: Plate::Pinstriped,
    meter: Skin::Striped,
    scene: Scene::DeskPattern,
    shell: Shell {
        finish: Finish::Brushed,
        body: [hex(0xe6e7ec), hex(0xa3a5b0)],
        edge: hex(0x3c3d49),
        name: hex(0x19191f),
        glass: hex(0xd6dfca),
        lit: hex(0x263020),
        corner: 8.,
    },
};

/// The font a theme's name, headings and window titles are set in, and how much larger than its
/// size it is drawn, as faces of one size differ in height.
struct Face {
    name: &'static str,
    data: &'static [u8],
    scale: f32,
}

macro_rules! face {
    ($file:literal, $scale:literal) => {
        Face {
            name: $file,
            data: include_bytes!(concat!("../fonts/", $file, ".ttf")),
            scale: $scale,
        }
    };
}

impl Theme {
    pub const ALL: [Self; 7] = [
        Self::Wired,
        Self::BacklitCel,
        Self::SkyDiary,
        Self::PaperLight,
        Self::CrtDark,
        Self::LunaBlue,
        Self::ClassicPlatinum,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Wired => "wired",
            Self::BacklitCel => "backlit-cel",
            Self::SkyDiary => "sky-diary",
            Self::PaperLight => "paper-light",
            Self::CrtDark => "crt-dark",
            Self::LunaBlue => "luna-blue",
            Self::ClassicPlatinum => "classic-platinum",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Wired => "Wired",
            Self::BacklitCel => "Backlit Cel",
            Self::SkyDiary => "Sky Diary",
            Self::PaperLight => "Paper Light",
            Self::CrtDark => "CRT Dark",
            Self::LunaBlue => "Luna Blue",
            Self::ClassicPlatinum => "Classic Platinum",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Wired => {
                "Humming power lines at dusk, violet shadows, and light that burns through them."
            }
            Self::BacklitCel => {
                "A painted night by the sea, with pink and gold light shone through the cel."
            }
            Self::SkyDiary => "Airy blue windows, pink highlights and painted clouds.",
            Self::PaperLight => {
                "An animator's layout sheet: white paper, pencil blue and correction red."
            }
            Self::CrtDark => "A waveform monitor in charcoal, traced in phosphor green.",
            Self::LunaBlue => "Early-2000s blue and olive, with a green hill under the sky.",
            Self::ClassicPlatinum => "Pinstripes, grey bevels and a patterned desktop.",
        }
    }

    pub fn look(self) -> &'static Look {
        match self {
            Self::Wired => &WIRED,
            Self::BacklitCel => &BACKLIT_CEL,
            Self::SkyDiary => &SKY_DIARY,
            Self::PaperLight => &PAPER_LIGHT,
            Self::CrtDark => &CRT_DARK,
            Self::LunaBlue => &LUNA_BLUE,
            Self::ClassicPlatinum => &CLASSIC_PLATINUM,
        }
    }

    fn face(self) -> Face {
        match self {
            Self::Wired => face!("DotGothic16", 1.),
            Self::BacklitCel => face!("ReggaeOne", 0.98),
            Self::SkyDiary => face!("KiwiMaru-Medium", 0.95),
            Self::PaperLight => face!("YuseiMagic", 1.04),
            Self::CrtDark => face!("B612-Bold", 0.92),
            Self::LunaBlue => face!("LibreFranklin-ExtraBold", 0.94),
            Self::ClassicPlatinum => face!("Jersey15", 1.3),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.id() == id)
    }

    pub fn apply(self, ctx: &egui::Context) {
        let look = self.look();
        let mut visuals = if look.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let line = |width: f32, color: Color32| Stroke::new(width, color);
        visuals.panel_fill = look.panel;
        visuals.window_fill = look.window;
        visuals.faint_bg_color = look.plate;
        visuals.extreme_bg_color = look.well;
        visuals.code_bg_color = look.plate;
        visuals.override_text_color = Some(look.text);
        visuals.hyperlink_color = look.link;
        visuals.selection.bg_fill = look.chosen();
        visuals.selection.stroke = line(1., look.text);
        visuals.window_stroke = line(1., look.border);
        visuals.widgets.noninteractive.bg_fill = look.panel;
        visuals.widgets.noninteractive.weak_bg_fill = look.plate;
        visuals.widgets.noninteractive.bg_stroke = line(1., look.border);
        visuals.widgets.noninteractive.fg_stroke.color = look.text;
        for (widget, fill, border) in [
            (
                &mut visuals.widgets.inactive,
                look.button,
                line(1., look.border),
            ),
            (
                &mut visuals.widgets.hovered,
                look.hovered,
                line(1.5, look.accent),
            ),
            (
                &mut visuals.widgets.active,
                look.pressed,
                line(1.5, look.accent),
            ),
            (
                &mut visuals.widgets.open,
                look.pressed,
                line(1., look.accent),
            ),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = border;
            widget.fg_stroke.color = look.text;
            widget.corner_radius = egui::CornerRadius::same(look.corner);
        }
        visuals.window_corner_radius = egui::CornerRadius::same(look.corner + 2);
        visuals.menu_corner_radius = egui::CornerRadius::same(look.corner);
        // A window on a dark theme glows onto what is behind it; on a light one it casts a
        // shadow.
        visuals.window_shadow = if look.light.strength > 0.9 {
            egui::epaint::Shadow {
                offset: [0, 0],
                blur: 34,
                spread: 2,
                color: look.light.halo.gamma_multiply(0.3),
            }
        } else {
            egui::epaint::Shadow {
                offset: [0, 5],
                blur: 14,
                spread: 1,
                color: Color32::from_black_alpha(80),
            }
        };
        visuals.collapsing_header_frame = true;
        visuals.slider_trailing_fill = true;
        // A button grows a little under the pointer and sinks while pressed, as a key would.
        visuals.widgets.hovered.expansion = 1.;
        visuals.widgets.active.expansion = -1.;

        let mut style = (*ctx.global_style()).clone();
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8., 8.);
        style.spacing.button_padding = egui::vec2(9., 5.);
        style.spacing.interact_size.y = 25.;
        style.spacing.slider_width = 120.;
        style.spacing.slider_rail_height = 5.;
        style.text_styles.insert(
            egui::TextStyle::Heading,
            FontId::new(18. * self.face().scale, lettering()),
        );
        // egui's 9 px is too small to read the notes and hints it is used for.
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(11.));
        // The same style whatever the system's light or dark preference: the theme is the
        // person's choice here, not the system's.
        ctx.all_styles_mut(|each| *each = style.clone());
        ctx.set_fonts(fonts(self));
        ctx.data_mut(|data| data.insert_temp(theme_id(), self));
    }
}

fn theme_id() -> egui::Id {
    egui::Id::new("crtsim theme")
}

/// The theme the interface is drawn in, once one is applied.
fn applied(ctx: &egui::Context) -> Option<Theme> {
    ctx.data(|data| data.get_temp(theme_id()))
}

/// How the theme the interface is drawn in looks.
pub fn look(ctx: &egui::Context) -> &'static Look {
    applied(ctx).unwrap_or_default().look()
}

/// The theme's lettering at `size`, for a name or a heading.
pub fn heading(ctx: &egui::Context, size: f32) -> FontId {
    match applied(ctx) {
        Some(theme) => FontId::new(size * theme.face().scale, lettering()),
        // egui knows the lettering only once a theme has set the fonts.
        None => FontId::proportional(size),
    }
}

/// The family that holds the theme's lettering.
fn lettering() -> FontFamily {
    FontFamily::Name("lettering".into())
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// egui's own fonts, with its monospace font, Hack, behind the proportional ones too: they lack
/// some symbols the interface writes, such as `→`, and egui draws a box for a missing one. The
/// theme's lettering has all of those behind it in turn.
fn fonts(theme: Theme) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.push("Hack".into());
    let mut lettered = proportional.clone();
    let face = theme.face();
    lettered.insert(0, face.name.into());
    fonts.families.insert(lettering(), lettered);
    fonts.font_data.insert(
        face.name.into(),
        egui::FontData::from_static(face.data).into(),
    );
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;
    use skrifa::MetadataProvider;

    #[test]
    fn theme_ids_are_unique_and_round_trip() {
        let ctx = egui::Context::default();
        for (index, theme) in Theme::ALL.into_iter().enumerate() {
            assert_eq!(Theme::from_id(theme.id()), Some(theme));
            assert!(!theme.name().is_empty());
            assert!(!theme.description().is_empty());
            assert!(!Theme::ALL[..index]
                .iter()
                .any(|other| other.id() == theme.id()));
            theme.apply(&ctx);
            let style = ctx.global_style();
            assert_eq!(style.visuals.selection.bg_fill, theme.look().chosen());
            assert_eq!(style.spacing.item_spacing, egui::vec2(8., 8.));
            assert!(std::ptr::eq(look(&ctx), theme.look()));
        }
        assert_eq!(Theme::from_id("unknown"), None);
    }

    /// The contrast between two colours, from 1 to 21, as WCAG measures it.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |c: Color32| {
            let linear = egui::Rgba::from(c);
            0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
        };
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        (a / b).max(b / a)
    }

    #[test]
    fn every_theme_can_be_read() {
        for theme in Theme::ALL {
            let look = theme.look();
            let around = &look.surround;
            for (what, text, ground) in [
                ("panel", look.text, look.panel),
                ("window", look.text, look.window),
                ("plate", look.text, look.plate),
                ("well", look.text, look.well),
                ("button", look.text, look.button),
                ("hovered", look.text, look.hovered),
                ("pressed", look.text, look.pressed),
                ("chosen", look.text, look.chosen()),
                ("link", look.link, look.window),
                ("toolbar's top", look.text, look.bar[0]),
                ("toolbar's foot", look.text, look.bar[1]),
                ("surround", around.text, around.fill),
                ("surround's accent", look.accent, around.fill),
                ("surround's well", around.text, around.well),
                ("surround's button", around.text, around.button),
                ("surround's hovered", around.text, around.hovered),
                ("surround's chosen", around.text, around.chosen),
                ("player's top", look.shell.name, look.shell.body[0]),
                ("player's display", look.shell.lit, look.shell.glass),
            ] {
                let contrast = contrast(text, ground);
                assert!(
                    contrast >= 4.5,
                    "{}'s {what}: {contrast:.1} to 1",
                    theme.name()
                );
            }
        }
    }

    /// Every character outside ASCII that the interface's code writes, and the presets'
    /// descriptions the gallery shows, has a glyph in the fonts the interface reads with.
    #[test]
    fn every_character_the_interface_writes_can_be_drawn() {
        fn characters(path: &std::path::Path, found: &mut std::collections::BTreeSet<char>) {
            if path.is_dir() {
                for entry in std::fs::read_dir(path).unwrap() {
                    characters(&entry.unwrap().path(), found);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let code = std::fs::read_to_string(path).unwrap();
                let lines = code.lines().filter(|l| !l.trim_start().starts_with("//"));
                found.extend(lines.flat_map(str::chars).filter(|c| !c.is_ascii()));
            }
        }
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut written = Default::default();
        characters(&crates.join("crtsim-app/src"), &mut written);
        characters(&crates.join("crtsim-core/src/presets.rs"), &mut written);
        characters(&crates.join("crtsim-core/src/settings.rs"), &mut written);
        // Read from the fonts themselves: egui's own `has_glyph` answers no for any character
        // in the font its replacement box comes from, such as ▶.
        let lacks = |theme: Theme, family: FontFamily, c: char| {
            let fonts = fonts(theme);
            !fonts.families[&family].iter().any(|name| {
                let data = &fonts.font_data[name];
                let face = skrifa::FontRef::from_index(&data.font, data.index).unwrap();
                face.charmap().map(c).is_some()
            })
        };
        // A scene's sign is written in its own theme's lettering, and nowhere else.
        for theme in Theme::ALL {
            for c in theme.look().scene.sign().chars() {
                assert!(!lacks(theme, lettering(), c), "{} lacks {c}", theme.name());
                written.remove(&c);
            }
        }
        let missing: String = written
            .into_iter()
            .filter(|&c| lacks(Theme::default(), FontFamily::Proportional, c))
            .collect();
        assert!(missing.is_empty(), "no glyph for {missing:?}");
    }
}
