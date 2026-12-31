//! The media player the picture is shown in: a body for each theme, as the players of the early
//! 2000s wore skins, with the picture's name along its top and a lit display under its screen.
//! The black a CRT is drawn on is then the player's own screen, sunk into it, rather than a
//! rectangle laid over the scenery, whatever shape the window is.
use crate::{light, theme::Look};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Shape, Stroke, Vec2};

/// What a player's body is made of.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Finish {
    /// Translucent plastic under a hard shine.
    Gloss,
    /// Metal brushed along its length.
    Brushed,
    /// Smoked plastic, fine lines moulded across it.
    Smoked,
    /// White card with pencil guides.
    Card,
}

/// How a theme's player looks.
pub struct Shell {
    pub finish: Finish,
    /// The body, from its top to its foot.
    pub body: [Color32; 2],
    pub edge: Color32,
    /// What is written on the body.
    pub name: Color32,
    /// The display, and what is lit in it.
    pub glass: Color32,
    pub lit: Color32,
    pub corner: f32,
}

/// What the player is doing, by the word in its display.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Still,
    Playing,
    Paused,
    Live,
    Working,
}

impl State {
    const fn word(self) -> &'static str {
        match self {
            Self::Still => "Still",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Live => "Live",
            Self::Working => "Working",
        }
    }
}

/// What the player's display says.
pub struct Showing<'a> {
    pub name: &'a str,
    pub state: State,
    /// The size of the picture, and how large it is on screen.
    pub size: Vec2,
    pub scale: f32,
    pub time: Option<String>,
}

/// Where a player is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub body: Rect,
    /// The screen, which the picture fills.
    pub screen: Rect,
}

/// The body around the screen: how wide its sides are, and how high its top and its foot.
fn rim(area: Rect) -> (f32, f32, f32) {
    if area.width() < 200. || area.height() < 170. {
        // No room for more than the picture.
        (0., 0., 0.)
    } else if area.width() < 520. || area.height() < 300. {
        (7., 23., 25.)
    } else {
        (14., 30., 35.)
    }
}

/// The player in the middle of `area`, its screen as large as `picture` is to be shown: to fit,
/// or at `zoom` with only what there is room for.
pub fn place(area: Rect, picture: Vec2, zoom: Option<f32>) -> Place {
    let (side, top, foot) = rim(area);
    let room = (area.size() - vec2(2. * side, top + foot)).max(Vec2::splat(1.));
    let picture = picture.max(Vec2::splat(1.));
    let screen = match zoom {
        None => picture * (room.x / picture.x).min(room.y / picture.y),
        Some(zoom) => (picture * zoom).min(room),
    };
    let body = Rect::from_center_size(area.center(), screen + vec2(2. * side, top + foot));
    Place {
        body,
        screen: Rect::from_min_size(body.min + vec2(side, top), screen),
    }
}

/// Fills a round-cornered `rect` with a gradient from its top to its foot.
fn body(painter: &egui::Painter, rect: Rect, corner: f32, [high, low]: [Color32; 2]) {
    let corner = corner.min(rect.width() / 2.).min(rect.height() / 2.);
    let mut mesh = egui::Mesh::default();
    let shade = |at: Pos2| {
        let down = (at.y - rect.top()) / rect.height().max(1.);
        crate::meter::blend(high, low, down.clamp(0., 1.))
    };
    mesh.colored_vertex(rect.center(), shade(rect.center()));
    let inner = rect.shrink(corner);
    let turns = [
        (inner.right_bottom(), 0.),
        (inner.left_bottom(), 90.),
        (inner.left_top(), 180.),
        (inner.right_top(), 270.),
    ];
    const STEPS: u32 = 8;
    for (center, from) in turns {
        for step in 0..=STEPS {
            let angle = (from + 90. * step as f32 / STEPS as f32).to_radians();
            let at = center + corner * vec2(angle.cos(), angle.sin());
            mesh.colored_vertex(at, shade(at));
        }
    }
    let around = 4 * (STEPS + 1);
    for n in 0..around {
        mesh.add_triangle(0, 1 + n, 1 + (n + 1) % around);
    }
    painter.add(Shape::mesh(mesh));
}

/// Paints the player at `place` under the picture, with what it is `showing`.
pub fn paint(ui: &egui::Ui, place: Place, look: &Look, showing: &Showing) {
    let painter = ui.painter();
    let shell = &look.shell;
    let Place {
        body: whole,
        screen,
    } = place;
    if whole.top() == screen.top() {
        painter.rect_filled(screen, 0., Color32::BLACK);
        return;
    }
    // Its shadow, so that it stands in front of the scenery.
    painter.add(
        egui::epaint::RectShape::filled(
            whole.translate(vec2(0., 7.)).expand(2.),
            shell.corner + 6.,
            Color32::from_black_alpha(190),
        )
        .with_blur_width(26.),
    );
    body(painter, whole, shell.corner, shell.body);
    finish(painter, whole, screen, shell);
    painter.rect_stroke(
        whole,
        shell.corner,
        Stroke::new(1.5, shell.edge),
        egui::StrokeKind::Outside,
    );
    painter.rect_stroke(
        whole.shrink(0.5),
        shell.corner,
        Stroke::new(1., Color32::from_white_alpha(70)),
        egui::StrokeKind::Inside,
    );
    // The screen is sunk into the body: dark where the body shades it, lit along its foot.
    let sunk = screen.expand(3.);
    painter.rect_filled(sunk, 3., Color32::BLACK);
    painter.line_segment(
        [
            sunk.left_bottom() + vec2(2., 0.5),
            sunk.right_bottom() + vec2(-2., 0.5),
        ],
        Stroke::new(1., Color32::from_white_alpha(110)),
    );
    painter.line_segment(
        [
            sunk.right_top() + vec2(0.5, 2.),
            sunk.right_bottom() + vec2(0.5, -2.),
        ],
        Stroke::new(1., Color32::from_white_alpha(60)),
    );
    title(painter, whole, screen, look, showing.name);
    display(painter, whole, screen, look, showing);
}

/// The body's surface: what catches the light on it.
fn finish(painter: &egui::Painter, whole: Rect, screen: Rect, shell: &Shell) {
    let top = Rect::from_min_max(whole.min, pos2(whole.right(), screen.top()));
    let foot = Rect::from_min_max(pos2(whole.left(), screen.bottom()), whole.max);
    match shell.finish {
        Finish::Gloss => {
            // Fainter on a dark body, whose lettering is light.
            let bright = if shell.body[0].intensity() > 0.6 {
                150
            } else {
                80
            };
            let shine = [bright, 22].map(Color32::from_white_alpha);
            for strip in [top, foot] {
                let upper = Rect::from_min_size(
                    strip.min + vec2(3., 2.),
                    vec2(strip.width() - 6., strip.height() * 0.42),
                );
                body(painter, upper, (shell.corner - 3.).max(1.), shine);
            }
        }
        Finish::Brushed => {
            let mut y = whole.top() + 2.;
            let mut n = 0;
            while y < whole.bottom() - 1. {
                let how = crate::screen::hash(n) % 26;
                let color = if n % 2 == 0 {
                    Color32::from_white_alpha(how as u8)
                } else {
                    Color32::from_black_alpha(how as u8)
                };
                // Short of the corners, which are round.
                let inset = (shell.corner - (y - whole.top()))
                    .max(shell.corner - (whole.bottom() - y))
                    .max(1.);
                painter.hline(
                    whole.left() + inset..=whole.right() - inset,
                    y,
                    Stroke::new(1., color),
                );
                y += 1.;
                n += 1;
            }
        }
        Finish::Smoked => {
            for strip in [top, foot] {
                let mut y = strip.top() + 3.;
                while y < strip.bottom() - 2. {
                    painter.hline(
                        strip.x_range().shrink(3.),
                        y,
                        Stroke::new(1., Color32::from_black_alpha(60)),
                    );
                    y += 3.;
                }
            }
            // A seam of light around the screen.
            light::halo(painter, screen.expand(3.), shell.lit, 9., 0.8, true);
            painter.rect_stroke(
                screen.expand(4.),
                3.,
                Stroke::new(1., shell.lit.gamma_multiply(0.75)),
                egui::StrokeKind::Outside,
            );
        }
        Finish::Card => {
            // The corner marks a layout sheet is lined up by.
            let pencil = Stroke::new(1., shell.edge.gamma_multiply(0.8));
            let frame = screen.expand(3.);
            for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                let at = frame.center() + frame.size() / 2. * vec2(x, y);
                painter.line_segment([at + vec2(2. * x, 0.), at + vec2(9. * x, 0.)], pencil);
                painter.line_segment([at + vec2(0., 2. * y), at + vec2(0., 9. * y)], pencil);
            }
        }
    }
}

/// The picture's name along the top, and the ridges a player is dragged by after it.
fn title(painter: &egui::Painter, whole: Rect, screen: Rect, look: &Look, name: &str) {
    let shell = &look.shell;
    let small = screen.top() - whole.top() < 28.;
    let middle = (whole.top() + screen.top() - 3.) / 2.;
    let size = if small { 12. } else { 14. };
    let left = whole.left() + shell.corner.max(10.);
    let right = whole.right() - shell.corner.max(10.);
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_owned(),
        crate::theme::heading(painter.ctx(), size),
        shell.name,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - left) * 0.7);
    let galley = painter.layout_job(job);
    let after = left + galley.size().x + 12.;
    painter.galley(
        pos2(left, middle - galley.size().y / 2.),
        galley,
        shell.name,
    );
    for ridge in -1..=1 {
        let y = (middle + ridge as f32 * 4.).round();
        if after < right {
            painter.hline(
                after..=right,
                y,
                Stroke::new(1., Color32::from_black_alpha(110)),
            );
            painter.hline(
                after..=right,
                y + 1.,
                Stroke::new(1., Color32::from_white_alpha(70)),
            );
        }
    }
}

/// The display under the screen, and the speaker beside it.
fn display(painter: &egui::Painter, whole: Rect, screen: Rect, look: &Look, showing: &Showing) {
    let shell = &look.shell;
    let small = whole.bottom() - screen.bottom() < 30.;
    let high = if small { 15. } else { 20. };
    let middle = (screen.bottom() + 3. + whole.bottom()) / 2.;
    let left = whole.left() + shell.corner.max(10.);
    let right = whole.right() - shell.corner.max(10.);
    let font = egui::FontId::monospace(if small { 9.5 } else { 11.5 });
    let mut said = vec![
        showing.state.word().to_owned(),
        format!("{} × {}", showing.size.x, showing.size.y),
        format!("{:.0}%", showing.scale * 100.),
    ];
    said.extend(showing.time.clone());
    let galleys: Vec<_> = said
        .into_iter()
        .map(|text| painter.layout_no_wrap(text, font.clone(), shell.lit))
        .collect();
    const GAP: f32 = 18.;
    let lamp = high * 0.9;
    let text: f32 = galleys.iter().map(|galley| galley.size().x + GAP).sum();
    let width = (lamp + text).min(right - left);
    let glass = Rect::from_min_size(pos2(left, middle - high / 2.), vec2(width, high));
    painter.rect_filled(glass.expand(1.), 3., Color32::from_black_alpha(150));
    painter.rect_filled(glass, 2., shell.glass);
    painter.hline(
        glass.x_range().shrink(1.),
        glass.bottom() + 1.5,
        Stroke::new(1., Color32::from_white_alpha(90)),
    );
    let within = painter.with_clip_rect(glass.intersect(painter.clip_rect()));
    let dark = shell.glass.intensity() < 0.4;
    let at = pos2(glass.left() + lamp * 0.55, middle);
    let on = match showing.state {
        State::Live => Color32::from_rgb(255, 72, 84),
        State::Working => Color32::from_rgb(234, 170, 60),
        _ => shell.lit,
    };
    light::halo(
        &within,
        Rect::from_center_size(at, Vec2::splat(5.)),
        on,
        6.,
        1.,
        dark,
    );
    within.circle_filled(at, 2.6, on);
    let mut x = glass.left() + lamp;
    for galley in galleys {
        let wide = galley.size().x + GAP;
        let pos = pos2(x, middle - galley.size().y / 2.);
        if dark {
            light::text(&within, pos, &galley, shell.lit, shell.lit, 0.45);
        } else {
            within.galley(pos, galley, shell.lit);
        }
        x += wide;
    }
    // The speaker, where there is room for one: holes punched in the body.
    let holes = Rect::from_min_max(
        pos2((glass.right() + 16.).max(right - 118.), middle - 6.),
        pos2(right, middle + 6.),
    );
    if holes.width() < 40. {
        return;
    }
    for row in 0..3 {
        let mut x = holes.right() - 2. - if row == 1 { 3. } else { 0. };
        while x > holes.left() {
            let hole = pos2(x, holes.top() + 1. + row as f32 * 5.);
            painter.circle_filled(hole + vec2(0., 1.), 1.5, Color32::from_white_alpha(70));
            painter.circle_filled(hole, 1.5, Color32::from_black_alpha(190));
            x -= 6.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_stays_in_its_area_and_its_screen_keeps_the_pictures_shape() {
        let picture = vec2(1280., 720.);
        for (width, height) in [
            (900., 700.),
            (900., 300.),
            (370., 640.),
            (1800., 260.),
            (150., 90.),
            (1., 1.),
        ] {
            let area = Rect::from_min_size(pos2(20., 30.), vec2(width, height));
            let Place { body, screen } = place(area, picture, None);
            let within = area.expand(0.01);
            assert!(
                within.contains_rect(body) && body.expand(0.01).contains_rect(screen),
                "{area:?} {body:?} {screen:?}"
            );
            let shape = screen.width() / screen.height();
            assert!((shape - picture.x / picture.y).abs() < 0.01, "{area:?}");
        }
    }

    #[test]
    fn a_zoomed_picture_has_a_screen_no_larger_than_there_is_room_for() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(900., 700.));
        let small = place(area, vec2(400., 300.), Some(1.));
        assert_eq!(small.screen.size(), vec2(400., 300.));
        let large = place(area, vec2(400., 300.), Some(4.));
        assert!(area.contains_rect(large.body) && large.screen.width() > 800.);
    }
}
