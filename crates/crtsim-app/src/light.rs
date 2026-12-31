//! Transmitted light: how the lit parts of the interface glow. In a 90s cel anime a lamp or a
//! screen was not painted bright; it was left out of the painting, and light shone through the
//! hole from behind the cel on a second exposure, so it burnt white in the middle and bled its
//! colour over whatever was beside it. The interface's lit parts are drawn the same way: a white
//! core, a halo added to what is under it rather than painted over it, and for the brightest a
//! cross-shaped flare. What is off is only paint.
//!
//! On a light theme there is nothing for added light to brighten, so its halos are a soft stain
//! of the colour instead.
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Vec2};

/// `color`, `how` bright, added to what is under it on a dark theme and laid over it on a light
/// one.
fn through(color: Color32, how: f32, dark: bool) -> Color32 {
    let how = how.clamp(0., 1.);
    if dark {
        let part = |c: u8| (f32::from(c) * how) as u8;
        // No alpha: the colour is added, and hides nothing.
        Color32::from_rgba_premultiplied(part(color.r()), part(color.g()), part(color.b()), 0)
    } else {
        color.gamma_multiply(how)
    }
}

/// Light added to what is under it, whatever the theme: for the scenery, which is always dark.
pub fn added(color: Color32, how: f32) -> Color32 {
    through(color, how, true)
}

/// The halo around something lit that fills `rect`, bleeding `reach` points past it.
pub fn halo(painter: &egui::Painter, rect: Rect, color: Color32, reach: f32, how: f32, dark: bool) {
    if how <= 0. {
        return;
    }
    // Two blurs: a tight one that hugs the light, and a wide faint one.
    for (spread, share) in [(0.45, 0.42), (1., 0.26)] {
        let blur = reach * spread * 2.;
        let shape = egui::epaint::RectShape::filled(
            rect.expand(reach * spread * 0.5),
            (rect.height() / 2.).min(6.) + reach * spread * 0.5,
            through(color, how * share, dark),
        )
        .with_blur_width(blur);
        painter.add(shape);
    }
}

/// A round pool of light `radius` across its middle to its edge.
pub fn pool(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, how: f32) {
    if how <= 0. || radius <= 0. {
        return;
    }
    // Rings of a falling curve, as light falls off, rather than one straight cone.
    const RINGS: [(f32, f32); 6] = [
        (0., 1.),
        (0.12, 0.72),
        (0.28, 0.4),
        (0.5, 0.16),
        (0.75, 0.04),
        (1., 0.),
    ];
    const AROUND: u32 = 32;
    let mut mesh = egui::Mesh::default();
    for (at, share) in RINGS {
        for step in 0..AROUND {
            let angle = std::f32::consts::TAU * step as f32 / AROUND as f32;
            mesh.colored_vertex(
                center + radius * at * Vec2::angled(angle),
                added(color, how * share),
            );
        }
    }
    for ring in 0..RINGS.len() as u32 - 1 {
        for step in 0..AROUND {
            let next = (step + 1) % AROUND;
            let (inner, outer) = (ring * AROUND, (ring + 1) * AROUND);
            mesh.add_triangle(inner + step, outer + step, outer + next);
            mesh.add_triangle(inner + step, outer + next, inner + next);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The cross a star filter draws through a bright point: four long points and four short ones,
/// brightest in the middle.
pub fn flare(painter: &egui::Painter, center: Pos2, reach: f32, color: Color32, how: f32) {
    if how <= 0. {
        return;
    }
    let mut mesh = egui::Mesh::default();
    for (turn, reach, share) in [(0., reach, 1.), (0.125, reach * 0.35, 0.5)] {
        for arm in 0..4 {
            let along = Vec2::angled(std::f32::consts::TAU * (arm as f32 / 4. + turn));
            let across = along.rot90() * (reach * 0.035).clamp(0.6, 2.2);
            let first = mesh.vertices.len() as u32;
            let bright = added(color, how * share);
            mesh.colored_vertex(center + across, bright);
            mesh.colored_vertex(center - across, bright);
            mesh.colored_vertex(center + along * reach, Color32::TRANSPARENT);
            mesh.add_triangle(first, first + 1, first + 2);
        }
    }
    painter.add(Shape::mesh(mesh));
    pool(painter, center, reach * 0.3, color, how * 0.8);
}

/// Text lit from behind: its letters in `core`, with `halo` bleeding out of them.
pub fn text(
    painter: &egui::Painter,
    pos: Pos2,
    galley: &std::sync::Arc<egui::Galley>,
    core: Color32,
    halo: Color32,
    how: f32,
) {
    if how > 0. {
        for (reach, share) in [(3.4, 0.06), (1.5, 0.08)] {
            for step in 0..8 {
                let off = reach * Vec2::angled(std::f32::consts::TAU * step as f32 / 8.);
                painter.galley_with_override_text_color(
                    pos + off,
                    galley.clone(),
                    added(halo, how * share),
                );
            }
        }
    }
    painter.galley_with_override_text_color(pos, galley.clone(), core);
}

/// A strike of light through the whole window, as when a cel is exposed: white at once, then
/// falling away in the theme's colour. It opens the app and marks a change of theme.
#[derive(Default)]
pub struct Strike(Option<web_time::Instant>);

/// How long a strike lasts, in seconds.
const STRIKE: f32 = 0.7;

impl Strike {
    /// Strikes now, if the interface's effects are full.
    pub fn now(&mut self, ctx: &egui::Context) {
        if crate::interface::effects(ctx).screen() {
            self.0 = Some(web_time::Instant::now());
            ctx.request_repaint();
        }
    }

    /// Draws the light over the window while it lasts.
    pub fn paint(&mut self, ctx: &egui::Context, light: Color32) {
        let Some(t) = self.0.map(|at| at.elapsed().as_secs_f32() / STRIKE) else {
            return;
        };
        if t >= 1. {
            self.0 = None;
            return;
        }
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("strike"));
        let painter = ctx.layer_painter(layer);
        let whole = ctx.content_rect();
        // The white goes first, then the colour it leaves.
        let white = (1. - t * 2.4).max(0.).powi(2);
        let tint = (1. - t).powi(3) * 0.5;
        painter.rect_filled(whole, 0., added(light, tint));
        painter.rect_filled(whole, 0., added(Color32::WHITE, white * 0.75));
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_is_added_on_a_dark_theme_and_laid_over_a_light_one() {
        let red = Color32::from_rgb(200, 100, 0);
        assert_eq!(through(red, 0.5, true).a(), 0);
        assert_eq!(through(red, 0.5, true).r(), 100);
        assert!(through(red, 0.5, false).a() > 0);
        assert_eq!(added(red, 0.), Color32::TRANSPARENT);
    }

    #[test]
    fn a_strike_fades_and_is_forgotten() {
        let ctx = egui::Context::default();
        let mut strike = Strike::default();
        strike.now(&ctx);
        assert!(strike.0.is_some(), "the default effects strike");
        strike.0 = Some(web_time::Instant::now() - web_time::Duration::from_secs(2));
        let mut output = ctx.run_ui(Default::default(), |ui| {
            strike.paint(ui.ctx(), Color32::WHITE);
        });
        output.textures_delta.clear();
        assert!(strike.0.is_none());
    }
}
