//! The scenery around the picture, and what the panels are made of: a painting for each theme,
//! drawn behind everything else on screen and never into the picture or an export. It is dark
//! and quiet where the picture and the controls are, so the CRT is judged against the same
//! ground whatever the theme.
//!
//! What moves in it moves on twos, twelve drawings a second, as cel animation did; only with the
//! interface's effects full, and only while a person is there to see it.
use crate::{light, theme::Look};
use eframe::egui::{self, epaint::Mesh, pos2, vec2, Color32, Pos2, Rect, Shape, Stroke, Vec2};

/// What is painted around the picture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scene {
    /// Utility poles and sagging wires over a town at dusk. Work sends pulses down the wires.
    PowerLines,
    /// A moonlit sea, its glints light shone through the cel.
    NightSea,
    /// Painted clouds at the blue hour.
    Clouds,
    /// The field guide, pegs and notes of an animator's layout sheet.
    LayoutSheet,
    /// A waveform monitor showing one line of colour bars.
    Waveform,
    /// A green hill under a deep blue sky.
    Hill,
    /// A tiled desktop pattern.
    DeskPattern,
}

/// How far through its movement a scene is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// Seconds, in twelfths; it stands still while nothing should move.
    t: f32,
    /// Whether the app is at work, on a preview or an export.
    busy: bool,
}

/// How many drawings a second, on twos.
const DRAWINGS: f64 = 12.;
/// How long, in seconds, a scene goes on moving after the person last did something.
const LINGER: f64 = 40.;

/// Where a scene's movement stands this frame, asking for the next drawing if it moves.
pub fn moment(ctx: &egui::Context, scene: Scene, busy: bool) -> Moment {
    #[derive(Clone, Copy, Default)]
    struct Clock {
        t: f64,
        seen: f64,
        active: f64,
    }
    let id = egui::Id::new("crtsim scene clock");
    let mut clock: Clock = ctx.data(|data| data.get_temp(id)).unwrap_or_default();
    let (now, focused, acted) = ctx.input(|i| {
        (
            i.time,
            i.focused,
            !i.events.is_empty() || i.pointer.any_down(),
        )
    });
    if acted || busy {
        clock.active = now;
    }
    let moves = scene.moves()
        && crate::interface::effects(ctx).screen()
        && focused
        && now - clock.active < LINGER;
    if moves {
        clock.t += (now - clock.seen).clamp(0., 0.25);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(1. / DRAWINGS));
    }
    clock.seen = now;
    ctx.data_mut(|data| data.insert_temp(id, clock));
    Moment {
        t: ((clock.t * DRAWINGS).floor() / DRAWINGS) as f32,
        busy,
    }
}

impl Scene {
    fn moves(self) -> bool {
        !matches!(self, Self::LayoutSheet | Self::Hill | Self::DeskPattern)
    }

    /// What is written in the scene's corner, in the theme's lettering: "picture tube",
    /// "transmitted light", "a fine sky" and "key drawing".
    pub const fn sign(self) -> &'static str {
        match self {
            Self::PowerLines => "ブラウン管",
            Self::NightSea => "透過光",
            Self::Clouds => "空日和",
            Self::LayoutSheet => "原画",
            Self::Waveform | Self::Hill | Self::DeskPattern => "",
        }
    }

    /// Paints the scene over `rect`, behind the picture and its controls.
    pub fn paint(self, ui: &egui::Ui, rect: Rect, look: &Look, moment: Moment) {
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0., look.surround.fill);
        match self {
            Self::PowerLines => power_lines(&painter, rect, look, moment),
            Self::NightSea => night_sea(&painter, rect, look, moment),
            Self::Clouds => clouds(&painter, rect, look, moment),
            Self::LayoutSheet => layout_sheet(&painter, rect, look),
            Self::Waveform => waveform(&painter, rect, look, moment),
            Self::Hill => hill(&painter, rect),
            Self::DeskPattern => desk_pattern(&painter, rect, look),
        }
        // The light of the set on what is behind it, more while it works.
        let framed: Option<Rect> = ui.data(|data| data.get_temp(framed_id()));
        if let Some(picture) = framed.filter(|_| look.light.strength > 0.) {
            let how = look.light.strength * if moment.busy { 0.75 } else { 0.4 };
            light::halo(&painter, picture, look.light.halo, 26., how, true);
        }
        self.write_sign(&painter, rect, look, moment);
    }

    /// Writes the sign in the top right corner, where there is room for it beside the controls.
    fn write_sign(self, painter: &egui::Painter, rect: Rect, look: &Look, moment: Moment) {
        if self.sign().is_empty() || rect.width() < 760. {
            return;
        }
        let font = crate::theme::heading(painter.ctx(), 24.);
        let galley = painter.layout_no_wrap(self.sign().into(), font, look.surround.text);
        let pos = pos2(rect.right() - 22. - galley.size().x, rect.top() + 14.);
        if self == Self::LayoutSheet {
            let red = look.light.second;
            painter.galley_with_override_text_color(pos, galley.clone(), red);
            let ring = Rect::from_min_size(pos, galley.size()).expand2(vec2(9., 3.));
            painter.add(Shape::ellipse_stroke(
                ring.center(),
                ring.size() / 2.,
                Stroke::new(1.6, red),
            ));
            return;
        }
        // Work lights the sign up.
        let how = if moment.busy { 1. } else { 0.55 };
        let core = crate::meter::blend(look.surround.border, look.light.core, how);
        light::text(painter, pos, &galley, core, look.light.halo, how * 1.6);
    }

    /// What a panel is made of: `rect` filled behind its contents, with the light of a light
    /// table following the pointer under it on a dark theme.
    pub fn panel(self, ui: &egui::Ui, rect: Rect, look: &Look) {
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        match self {
            Self::PowerLines => {
                shade(&painter, rect, &[(0., look.panel), (1., hex(0x150e26))]);
                blotches(&painter, rect, 0.2);
            }
            Self::NightSea => shade(&painter, rect, &[(0., look.panel), (1., hex(0x2f2266))]),
            Self::Clouds => shade(&painter, rect, &[(0., look.panel), (1., hex(0xc6d3e8))]),
            Self::LayoutSheet => sheet_rules(&painter, rect),
            Self::Waveform => {
                let mut y = rect.top();
                while y < rect.bottom() {
                    painter.hline(
                        rect.x_range(),
                        y,
                        Stroke::new(1., Color32::from_black_alpha(38)),
                    );
                    y += 3.;
                }
            }
            Self::Hill => shade(&painter, rect, &[(0., look.panel), (1., hex(0xd3dcbb))]),
            Self::DeskPattern => {}
        }
        if look.dark && crate::interface::effects(ui.ctx()).glide() > 0. {
            if let Some(pointer) = ui.ctx().pointer_latest_pos().filter(|p| rect.contains(*p)) {
                let how = 0.26 * look.light.strength;
                light::pool(&painter, pointer, 190., look.light.halo, how);
            }
        }
    }
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// A number from 0 to 1 that is always the same for `seed`.
fn random(seed: u32) -> f32 {
    crate::screen::hash(seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995) as f32 / u32::MAX as f32
}

/// Fills `rect` with a gradient down through `stops`, each a fraction of its height.
fn shade(painter: &egui::Painter, rect: Rect, stops: &[(f32, Color32)]) {
    for pair in stops.windows(2) {
        let y = |at: f32| egui::lerp(rect.y_range(), at);
        let band = Rect::from_x_y_ranges(rect.x_range(), y(pair[0].0)..=y(pair[1].0));
        crate::chrome::gradient(painter, band, pair[0].1, pair[1].1);
    }
}

/// A texture named `name` that repeats, made once by `pixel` from each place in it.
fn tile(
    ctx: &egui::Context,
    name: &'static str,
    size: usize,
    pixel: impl Fn(usize, usize) -> Color32,
) -> egui::TextureId {
    let id = egui::Id::new(("crtsim tile", name));
    if let Some(texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return texture.id();
    }
    let pixels = (0..size * size)
        .map(|i| pixel(i % size, i / size))
        .collect();
    let texture = ctx.load_texture(
        name,
        egui::ColorImage::new([size, size], pixels),
        egui::TextureOptions {
            wrap_mode: egui::TextureWrapMode::Repeat,
            ..egui::TextureOptions::NEAREST
        },
    );
    let made = texture.id();
    ctx.data_mut(|data| data.insert_temp(id, texture));
    made
}

/// Covers `points`, a convex shape, with a repeating `texture` of `size` points a side.
fn papered(points: &[Pos2], texture: egui::TextureId, size: f32, tint: Color32) -> Shape {
    let mut mesh = Mesh::with_texture(texture);
    for &pos in points {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: (pos.to_vec2() / size).to_pos2(),
            color: tint,
        });
    }
    for next in 2..points.len() as u32 {
        mesh.add_triangle(0, next - 1, next);
    }
    Shape::mesh(mesh)
}

/// The blood-red that pools in Wired's shadows: ragged stains with specks around them, as wet
/// paint leaves on paper.
fn blotch_tile(ctx: &egui::Context) -> egui::TextureId {
    const SIZE: usize = 256;
    // Smooth noise that repeats across the tile, its features `cells` to a side.
    let noise = |x: usize, y: usize, cells: usize, salt: u32| {
        let step = SIZE / cells;
        let corner =
            |cx: usize, cy: usize| random(((cy % cells) * cells + cx % cells) as u32 + salt * 7919);
        let ease = |v: usize| {
            let t = (v % step) as f32 / step as f32;
            t * t * (3. - 2. * t)
        };
        let (cx, cy) = (x / step, y / step);
        egui::lerp(
            egui::lerp(corner(cx, cy)..=corner(cx + 1, cy), ease(x))
                ..=egui::lerp(corner(cx, cy + 1)..=corner(cx + 1, cy + 1), ease(x)),
            ease(y),
        )
    };
    tile(ctx, "blotches", SIZE, |x, y| {
        let stain = 0.5 * noise(x, y, 8, 1) + 0.3 * noise(x, y, 32, 2) + 0.2 * noise(x, y, 64, 3);
        let speck = 0.35 * noise(x, y, 8, 1) + 0.65 * noise(x, y, 128, 4);
        let edge = |v: f32, from: f32| ((v - from) / 0.05).clamp(0., 1.);
        let red = edge(stain, 0.56) * (0.45 + 0.8 * (stain - 0.56) / 0.2);
        let red = red.max(0.7 * edge(speck, 0.76)).min(1.);
        Color32::from_rgb(168, 26, 66).gamma_multiply(red * 0.62)
    })
}

fn blotches(painter: &egui::Painter, rect: Rect, how: f32) {
    let texture = blotch_tile(painter.ctx());
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    painter.add(papered(
        &corners,
        texture,
        256.,
        Color32::WHITE.gamma_multiply(how),
    ));
}

/// The hard-edged shadow across a plate's lower right, as a cel is painted in two tones, with
/// Wired's blotches in it if `blotched`.
pub fn cel_shadow(ctx: &egui::Context, rect: Rect, color: Color32, blotched: bool) -> Vec<Shape> {
    let lean = (rect.height() * 0.8).min(rect.width() * 0.45);
    let points = vec![
        pos2(rect.right() - 26., rect.top()),
        rect.right_top(),
        rect.right_bottom(),
        pos2(rect.right() - 60. - lean, rect.bottom()),
    ];
    let mut shapes = vec![Shape::convex_polygon(points.clone(), color, Stroke::NONE)];
    if blotched {
        shapes.push(papered(
            &points,
            blotch_tile(ctx),
            256.,
            Color32::WHITE.gamma_multiply(0.7),
        ));
    }
    shapes
}

/// Notes where the picture was drawn, for the scenery around it in the next frame.
pub fn framed(ctx: &egui::Context, picture: Rect) {
    ctx.data_mut(|data| data.insert_temp(framed_id(), picture));
}

fn framed_id() -> egui::Id {
    egui::Id::new("crtsim scene picture")
}

/// Where the land or sea begins: halfway down the strip below the picture, so that it shows.
fn horizon(painter: &egui::Painter, rect: Rect) -> f32 {
    let picture: Option<Rect> = painter.ctx().data(|data| data.get_temp(framed_id()));
    let foot = picture.map_or(rect.bottom(), |picture| picture.bottom());
    let strip = (rect.bottom() - foot).max(56.).min(rect.height() * 0.4);
    rect.bottom() - strip * 0.42
}

/// Whether a light at `at` would shine through the picture's controls, at the top left.
fn behind_controls(rect: Rect, at: Pos2) -> bool {
    at.x < rect.left() + 590. && at.y < rect.top() + 104.
}

/// How far from the top of `rect` a light `right` from its right edge hangs: `high`, or under
/// the picture's controls where they reach that far.
fn hung_at(rect: Rect, right: f32, high: f32) -> f32 {
    let at = pos2(rect.right() - right, rect.top() + high);
    if behind_controls(rect, at) {
        rect.top() + high + 104.
    } else {
        at.y
    }
}

/// The sky from the top of `rect` down to `foot`: `high` colours, each a fraction of the way,
/// and `low` ones, each so many points above the foot, so that a sunset keeps its depth however
/// tall the sky is.
fn sky(
    painter: &egui::Painter,
    rect: Rect,
    foot: f32,
    high: &[(f32, Color32)],
    low: &[(f32, Color32)],
) {
    let height = (foot - rect.top()).max(1.);
    let mut stops: Vec<(f32, Color32)> = high.to_vec();
    let last = high.last().map_or(0., |stop| stop.0);
    stops.extend(
        low.iter()
            .map(|(up, color)| ((1. - up / height).clamp(last, 1.), *color)),
    );
    let sky = Rect::from_min_max(rect.min, pos2(rect.right(), foot));
    shade(painter, sky, &stops);
}

fn power_lines(painter: &egui::Painter, rect: Rect, look: &Look, moment: Moment) {
    let ground = horizon(painter, rect);
    sky(
        painter,
        rect,
        ground,
        &[(0., look.surround.fill), (0.5, hex(0x1d1036))],
        &[
            (150., hex(0x3a1746)),
            (52., hex(0x4f1d45)),
            (0., hex(0x712a49)),
        ],
    );
    blotches(
        painter,
        Rect::from_min_max(rect.min, pos2(rect.right(), ground)),
        0.34,
    );
    // The last of the sun, behind the roofs.
    let sun = pos2(rect.left() + rect.width() * 0.36, ground + 6.);
    light::pool(painter, sun, 170., hex(0xff8a4a), 0.3);
    let night = hex(0x0b0613);
    let left = rect.left();
    // The town, a flat silhouette with a few windows left lit.
    let mut x = left - 20.;
    let mut n = 0;
    while x < rect.right() {
        let width = 26. + 52. * random(n * 3);
        let height = 8. + 40. * random(n * 3 + 1).powi(2);
        let roof = ground - height;
        painter.rect_filled(
            Rect::from_x_y_ranges(x..=x + width + 1., roof..=ground + 1.),
            0.,
            night,
        );
        for window in 0..3 {
            let seed = n * 31 + window;
            if random(seed) > 0.7 && height > 18. {
                let at = pos2(
                    x + 6. + (width - 14.) * random(seed + 5),
                    roof + 6. + (height - 12.) * random(seed + 9),
                );
                let color = if random(seed + 2) > 0.45 {
                    hex(0xffb765)
                } else {
                    look.light.halo
                };
                let pane = Rect::from_min_size(at, vec2(3., 4.));
                light::halo(painter, pane, color, 9., 1., true);
                painter.rect_filled(pane, 0., crate::meter::blend(color, Color32::WHITE, 0.6));
            }
        }
        x += width;
        n += 1;
    }
    painter.rect_filled(Rect::from_min_max(pos2(left, ground), rect.max), 0., night);
    // Two poles, the nearer one tall at the right, and the wires they carry.
    let far = left + rect.width() * 0.2;
    let near = rect.right() - (rect.width() * 0.2).max(190.);
    let far_top = rect.top() + 34. + rect.height() * 0.05;
    let near_top = hung_at(rect, rect.right() - near, 12.);
    let hung = |x: f32, top: f32, size: f32, wire: usize| {
        let (arm, along) = [(0., -1.), (0., -0.45), (0., 0.8), (1., -0.8), (1., 0.7)][wire];
        pos2(x + along * 34. * size, top + (10. + arm * 17.) * size)
    };
    let cable = Stroke::new(1.1, hex(0x4d3973));
    for wire in 0..5 {
        let from = pos2(left - 60., rect.top() + 6. + 13. * wire as f32);
        let a = hung(far, far_top, 0.7, wire);
        let b = hung(near, near_top, 1., wire);
        let to = pos2(rect.right() + 80., rect.top() + 34. + 15. * wire as f32);
        let sag = 16. + 5. * (wire % 3) as f32;
        for (start, end, sag) in [(from, a, sag * 0.5), (a, b, sag * 1.5), (b, to, sag * 0.4)] {
            painter.add(Shape::line(
                (0..=28)
                    .map(|i| slung(start, end, sag, i as f32 / 28.))
                    .collect(),
                cable,
            ));
        }
        // A pulse of light runs down a wire now and then, and down all of them at work.
        let speed = if moment.busy { 0.75 } else { 0.22 };
        let every = if moment.busy { 1. } else { 5. };
        let through = (moment.t * speed + random(wire as u32 + 40) * every) % every;
        if moment.t > 0. && through < 1. {
            for (behind, how) in [(0., 1.), (0.012, 0.6), (0.024, 0.35), (0.036, 0.18)] {
                let at = slung(a, b, sag * 1.5, (through - behind).clamp(0., 1.));
                light::pool(painter, at, 15., look.light.halo, how);
                painter.circle_filled(at, 1.7 * how, look.light.core.gamma_multiply(how));
            }
        }
    }
    pole(painter, far, far_top, ground, 0.7, night);
    pole(painter, near, near_top, ground, 1., night);
    // The lamp on the near pole, which hums and, now and then, stutters.
    let lamp = pos2(near + 31., near_top + 50.);
    painter.line_segment([pos2(near, near_top + 58.), lamp], Stroke::new(2.5, night));
    let stutter = moment.t > 0. && random((moment.t * 12.) as u32) > 0.975;
    let how = if stutter { 0.35 } else { 1. };
    light::pool(painter, lamp, 120., look.light.halo, 0.5 * how);
    light::flare(painter, lamp, 64., look.light.core, 0.8 * how);
    painter.circle_filled(lamp, 4., look.light.core.gamma_multiply(how));
}

/// A point `along` a wire from `from` to `to` that hangs `sag` at its middle.
fn slung(from: Pos2, to: Pos2, sag: f32, along: f32) -> Pos2 {
    from.lerp(to, along) + vec2(0., sag * 4. * along * (1. - along))
}

/// A utility pole: its post, two crossarms with insulators, and a transformer.
fn pole(painter: &egui::Painter, x: f32, top: f32, foot: f32, size: f32, color: Color32) {
    // Lit along its right by the dusk.
    let rim = hex(0x7a3156);
    let part = |rect: Rect| {
        painter.rect_filled(rect, 0., color);
        painter.vline(rect.right(), rect.y_range(), Stroke::new(1., rim));
    };
    part(Rect::from_x_y_ranges(
        x - 2.6 * size..=x + 2.6 * size,
        top..=foot,
    ));
    for (arm, reach) in [(0., 37.), (1., 31.)] {
        let y = top + (13. + arm * 17.) * size;
        part(Rect::from_center_size(
            pos2(x, y),
            vec2(2. * reach, 3.4) * size,
        ));
    }
    for (arm, along) in [(0., -1.), (0., -0.45), (0., 0.8), (1., -0.8), (1., 0.7)] {
        let at = pos2(x + along * 34. * size, top + (9.5 + arm * 17.) * size);
        painter.rect_filled(Rect::from_center_size(at, vec2(3., 6.) * size), 1., rim);
    }
    part(Rect::from_min_size(
        pos2(x - 14. * size, top + 40. * size),
        vec2(11., 19.) * size,
    ));
}

fn night_sea(painter: &egui::Painter, rect: Rect, look: &Look, moment: Moment) {
    let shore = horizon(painter, rect);
    sky(
        painter,
        rect,
        shore,
        &[(0., look.surround.fill), (0.5, hex(0x16226a))],
        &[
            (170., hex(0x352a86)),
            (60., hex(0x7a3a8a)),
            (0., hex(0xb54a78)),
        ],
    );
    let above = shore - rect.top();
    let stars = (rect.width() * rect.height() / 9000.) as u32;
    for star in 0..stars {
        let at = pos2(
            egui::lerp(rect.x_range(), random(star * 5)),
            rect.top() + above * 0.8 * random(star * 5 + 1),
        );
        let twinkle = 0.55 + 0.45 * (moment.t * (1. + random(star)) + star as f32).sin();
        let size = random(star * 5 + 2);
        if size > 0.93 && !behind_controls(rect, at) {
            light::flare(painter, at, 7. + 8. * size, look.light.core, twinkle);
        }
        painter.circle_filled(
            at,
            0.4 + 0.8 * size,
            light::added(Color32::WHITE, twinkle * 0.8),
        );
    }
    // The moon: a hole in the cel.
    let aside = (rect.width() * 0.2).max(170.);
    let moon = pos2(rect.right() - aside, hung_at(rect, aside, 42.));
    light::pool(painter, moon, 150., look.light.halo, 0.42);
    light::pool(painter, moon, 62., look.light.second, 0.5);
    painter.circle_filled(moon, 19., look.light.core);
    light::flare(painter, moon, 92., look.light.second, 0.5);

    let drift = moment.t * 1.2;
    for (at, width, height, seed) in [
        (0.02, 0.3, 58., 3),
        (0.42, 0.2, 34., 9),
        (0.7, 0.36, 70., 21),
    ] {
        let width = rect.width() * width;
        let start = rect.left() + rect.width() * at - 30. + drift % 40.;
        cumulus(
            painter,
            Rect::from_min_max(pos2(start, shore - height), pos2(start + width, shore)),
            seed,
            [hex(0xffa49b), hex(0x8f4a93), hex(0x3c2f82)],
        );
    }
    let sea = Rect::from_min_max(pos2(rect.left(), shore), rect.max);
    shade(
        painter,
        sea,
        &[
            (0., hex(0x7a3b86)),
            (0.12, hex(0x232a78)),
            (1., hex(0x0a1036)),
        ],
    );
    // The moon's path: glints, each a hole that opens and shuts.
    let glints = 90;
    for glint in 0..glints {
        let depth = random(glint * 3).powf(1.3);
        let spread = 26. + depth * sea.width() * 0.16;
        let at = pos2(
            moon.x + (random(glint * 3 + 1) * 2. - 1.) * spread,
            sea.top() + 2. + depth * (sea.height() - 6.),
        );
        let blink = (moment.t * (2. + 3. * random(glint)) + random(glint + 7) * 6.3).sin();
        let how = 0.35 + 0.65 * blink;
        if how <= 0. {
            continue;
        }
        let dash = Rect::from_center_size(at, vec2(4. + 11. * depth, 1.1 + 0.9 * depth));
        light::halo(painter, dash, look.light.second, 7., how, true);
        painter.rect_filled(dash, 1., look.light.core.gamma_multiply(how));
        if glint % 17 == 0 {
            light::flare(painter, at, 17., look.light.core, how);
        }
    }
}

/// A bank of cumulus standing on the foot of `area`, painted as a cel is in three flat tones:
/// lit, body and shade.
fn cumulus(painter: &egui::Painter, area: Rect, seed: u32, tones: [Color32; 3]) {
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(Rect::from_min_max(
        pos2(f32::NEG_INFINITY, f32::NEG_INFINITY),
        pos2(f32::INFINITY, area.bottom()),
    )));
    // Close enough together to overlap, however low the bank.
    let puffs = (area.width() / (area.height() * 0.3).clamp(6., 17.)).ceil() as u32;
    let puff = |i: u32| {
        let along = (i as f32 + 0.5) / puffs as f32;
        // Tall in the middle, with a shoulder to one side.
        let rise =
            (std::f32::consts::PI * along).sin().powf(0.8) * (0.55 + 0.45 * random(seed + i));
        let radius = area.height() * (0.22 + 0.24 * random(seed * 7 + i));
        let center = pos2(
            egui::lerp(area.x_range(), along),
            area.bottom() - (rise * area.height() - radius).max(0.),
        );
        (center, radius)
    };
    for (tone, offset, share) in [
        (0, vec2(0., 0.), 1.),
        (1, vec2(2.5, 5.), 0.97),
        (2, vec2(5., 15.), 0.92),
    ] {
        for i in 0..puffs {
            let (center, radius) = puff(i);
            painter.circle_filled(center + offset, radius * share, tones[tone]);
            // The body below each puff.
            painter.rect_filled(
                Rect::from_min_max(
                    center + offset - vec2(radius * 0.8, 0.),
                    pos2(center.x + offset.x + radius * 0.8, area.bottom() + 1.),
                ),
                0.,
                tones[tone],
            );
        }
    }
}

fn clouds(painter: &egui::Painter, rect: Rect, look: &Look, moment: Moment) {
    shade(
        painter,
        rect,
        &[
            (0., look.surround.fill),
            (0.6, hex(0x1a3f66)),
            (1., hex(0x34688f)),
        ],
    );
    let drift = moment.t * 1.5;
    let tones = [hex(0x86aed0), hex(0x4e7ba6), hex(0x2f5880)];
    let foot = horizon(painter, rect) + 6.;
    for (at, width, height, seed) in [
        (0., 0.28, 74., 5),
        (0.3, 0.22, 44., 11),
        (0.62, 0.44, 92., 2),
    ] {
        let width = rect.width() * width;
        let start = rect.left() - 24. + rect.width() * at + drift % 60.;
        cumulus(
            painter,
            Rect::from_min_max(pos2(start, foot - height), pos2(start + width, foot)),
            seed,
            tones,
        );
    }
    painter.rect_filled(
        Rect::from_min_max(pos2(rect.left(), foot - 1.), rect.max),
        0.,
        tones[2],
    );
    for star in 0..24 {
        let at = pos2(
            egui::lerp(rect.x_range(), random(star * 9 + 1)),
            rect.top() + 14. + rect.height() * 0.35 * random(star * 9 + 2),
        );
        if behind_controls(rect, at) {
            continue;
        }
        let twinkle = 0.6 + 0.4 * (moment.t * 1.3 + star as f32 * 1.7).sin();
        let color = if star % 3 == 0 {
            look.light.halo
        } else {
            hex(0xe9f3ff)
        };
        light::flare(painter, at, 6. + 10. * random(star * 9 + 3), color, twinkle);
    }
}

fn layout_sheet(painter: &egui::Painter, rect: Rect, look: &Look) {
    let blue = look.accent;
    let guide = Stroke::new(1., blue.gamma_multiply(0.34));
    let faint = Stroke::new(1., blue.gamma_multiply(0.15));
    // A field guide: frames one inside the next, their diagonals and their centre.
    let fields = 9;
    for field in 0..fields {
        let share = 1. - field as f32 / fields as f32;
        let frame = Rect::from_center_size(rect.center(), (rect.size() - Vec2::splat(14.)) * share);
        painter.rect_stroke(
            frame,
            0.,
            if field % 3 == 0 { guide } else { faint },
            egui::StrokeKind::Middle,
        );
    }
    painter.line_segment([rect.left_top(), rect.right_bottom()], faint);
    painter.line_segment([rect.right_top(), rect.left_bottom()], faint);
    painter.hline(rect.x_range(), rect.center().y, guide);
    painter.vline(rect.center().x, rect.y_range(), guide);
    // The pegs' holes, along the foot of the sheet.
    let y = rect.bottom() - 15.;
    let hole = look.surround.well;
    let edge = Stroke::new(1., look.surround.border);
    painter.circle(pos2(rect.center().x, y), 6., hole, edge);
    for side in [-1., 1.] {
        painter.rect(
            Rect::from_center_size(pos2(rect.center().x + side * 104., y), vec2(28., 8.)),
            1.,
            hole,
            edge,
            egui::StrokeKind::Middle,
        );
    }
}

/// The ruled columns of a timing sheet, down a panel.
fn sheet_rules(painter: &egui::Painter, rect: Rect) {
    let blue = hex(0x5aa7d6);
    let mut row = 0;
    let mut y = rect.top();
    while y < rect.bottom() {
        // Every sixth drawing is ruled heavier, a quarter of a second.
        let how = if row % 6 == 0 { 0.3 } else { 0.12 };
        painter.hline(rect.x_range(), y, Stroke::new(1., blue.gamma_multiply(how)));
        y += 12.;
        row += 1;
    }
}

fn waveform(painter: &egui::Painter, rect: Rect, look: &Look, moment: Moment) {
    let green = look.light.halo;
    let pitch = 46.;
    let rule = Stroke::new(1., green.gamma_multiply(0.09));
    let mut x = rect.center().x % pitch + rect.left() - pitch;
    while x < rect.right() {
        painter.vline(x, rect.y_range(), rule);
        x += pitch;
    }
    let mut y = rect.top() + rect.height() % pitch;
    while y < rect.bottom() {
        painter.hline(rect.x_range(), y, rule);
        y += pitch;
    }
    // One line of a composite signal: its sync, its burst, then colour bars falling in steps,
    // each with its own swing of subcarrier.
    let foot = horizon(painter, rect) + 10.;
    let height = 62.;
    let level = |along: f32| {
        let carrier = (along * 900. + moment.t * 2.).sin();
        match along {
            a if a < 0.02 => 0.,
            a if a < 0.075 => -0.4,
            a if a < 0.09 => 0.,
            a if a < 0.14 => 0.2 * carrier,
            a if a < 0.16 => 0.,
            a if a < 0.97 => {
                let bar = ((a - 0.16) / 0.81 * 8.) as usize;
                let luma = [1., 0.89, 0.7, 0.59, 0.41, 0.3, 0.11, 0.][bar.min(7)];
                let chroma = [0., 0.22, 0.31, 0.29, 0.29, 0.31, 0.22, 0.][bar.min(7)];
                luma * 0.75 + chroma * carrier * 0.6
            }
            _ => 0.,
        }
    };
    let trace: Vec<Pos2> = (0..=(rect.width() / 1.5) as usize)
        .map(|step| {
            let x = rect.left() + step as f32 * 1.5;
            let along = (x - rect.left()) / rect.width();
            pos2(x, foot - level(along) * height)
        })
        .collect();
    let how = if moment.busy { 1. } else { 0.55 };
    painter.add(Shape::line(
        trace.clone(),
        Stroke::new(6., light::added(green, 0.1 * how)),
    ));
    painter.add(Shape::line(
        trace.clone(),
        Stroke::new(1.2, light::added(green, 0.75 * how)),
    ));
    // The beam, writing the line again and again.
    if moment.t > 0. {
        let sweep = (moment.t * if moment.busy { 0.6 } else { 0.16 }).fract();
        let at = trace[((trace.len() - 1) as f32 * sweep) as usize];
        light::pool(painter, at, 34., green, 0.9);
        painter.circle_filled(at, 2., look.light.core);
    }
}

fn hill(painter: &egui::Painter, rect: Rect) {
    shade(
        painter,
        rect,
        &[
            (0., hex(0x0d2350)),
            (0.55, hex(0x1d4c97)),
            (1., hex(0x5c95d8)),
        ],
    );
    let land = horizon(painter, rect);
    for (at, width, height, seed) in [
        (0.05, 0.26, 26., 4),
        (0.5, 0.2, 20., 8),
        (0.74, 0.3, 34., 6),
    ] {
        let start = rect.left() + rect.width() * at;
        cumulus(
            painter,
            Rect::from_min_max(
                pos2(start, land - 22. - height),
                pos2(start + rect.width() * width, land - 22.),
            ),
            seed,
            [hex(0xb8d0ee), hex(0x9bbbe4), hex(0x7fa6da)],
        );
    }
    // Two rolls of the hill, each lit along its brow.
    for (crest, swell, at, tones) in [
        (land - 20., 30., 0.75, [hex(0x5f9a3e), hex(0x2f6430)]),
        (land + 6., 34., 0.25, [hex(0x74b043), hex(0x1f4a2a)]),
    ] {
        let mut mesh = Mesh::default();
        let steps = 48;
        for step in 0..=steps {
            let along = step as f32 / steps as f32;
            let x = egui::lerp(rect.x_range(), along);
            let brow = crest + swell * ((along - at) * 2.6).powi(2).min(1.4);
            mesh.colored_vertex(pos2(x, brow), tones[0]);
            mesh.colored_vertex(pos2(x, brow + 42.), tones[1]);
            mesh.colored_vertex(pos2(x, rect.bottom() + 60.), tones[1]);
            if step > 0 {
                let i = step * 3;
                for (a, b) in [(0, 1), (1, 2)] {
                    mesh.add_triangle(i - 3 + a, i + a, i + b);
                    mesh.add_triangle(i - 3 + a, i + b, i - 3 + b);
                }
            }
        }
        painter.add(Shape::mesh(mesh));
    }
}

fn desk_pattern(painter: &egui::Painter, rect: Rect, look: &Look) {
    // An eight-pixel tile of the kind a desktop was covered with.
    const ROWS: [u8; 8] = [
        0b1000_1000,
        0b0101_0000,
        0b0010_0010,
        0b0000_0101,
        0b1000_1000,
        0b0000_0101,
        0b0010_0010,
        0b0101_0000,
    ];
    let raised = look.surround.button.gamma_multiply(0.7);
    let texture = tile(painter.ctx(), "desk pattern", 8, |x, y| {
        if ROWS[y] >> (7 - x) & 1 == 1 {
            raised
        } else {
            Color32::TRANSPARENT
        }
    });
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    painter.add(papered(&corners, texture, 16., Color32::WHITE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{interface, theme::Theme};

    #[test]
    fn every_scene_paints_at_any_size_and_moves_only_with_full_effects() {
        for effects in interface::Effects::ALL {
            for theme in Theme::ALL {
                let ctx = egui::Context::default();
                theme.apply(&ctx);
                interface::Interface {
                    effects,
                    ..Default::default()
                }
                .apply(&ctx);
                let look = theme.look();
                let mut last = Moment::default();
                for frame in 0..4 {
                    let input = egui::RawInput {
                        time: Some(f64::from(frame) * 0.2),
                        focused: true,
                        events: vec![egui::Event::PointerMoved(pos2(5., 5.))],
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        last = moment(ui.ctx(), look.scene, frame == 3);
                        for size in [vec2(1400., 900.), vec2(300., 200.), vec2(20., 10.)] {
                            let rect = Rect::from_min_size(Pos2::ZERO, size);
                            look.scene.paint(ui, rect, look, last);
                            look.scene.panel(ui, rect, look);
                        }
                    });
                    // No renderer takes the textures in a test.
                    output.textures_delta.clear();
                }
                assert_eq!(
                    last.t > 0.,
                    effects.screen() && look.scene.moves(),
                    "{} with {effects:?} effects",
                    theme.name()
                );
            }
        }
    }
}
