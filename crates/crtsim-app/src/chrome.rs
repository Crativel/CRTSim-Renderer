//! Native workbench chrome; all decoration stays outside rendered media.
use crate::{
    light,
    meter::blend,
    scene,
    theme::{self, Look},
};
use eframe::egui::{self, Color32, Rect, Shape, Stroke};

/// Narrower than this, in points, a screen holds the settings below the picture rather than
/// beside it: a phone held upright.
const NARROW: f32 = 640.;

/// Whether the screen is too narrow for the settings beside the picture.
pub fn narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < NARROW
}

/// The room a window has on the screen, less a margin around it.
fn room(ctx: &egui::Context) -> egui::Vec2 {
    (ctx.content_rect().size() - egui::Vec2::splat(16.)).max(egui::Vec2::splat(120.))
}

/// A window that opens no wider than the screen, as on a phone, and as wide as it asks
/// elsewhere.
pub trait Fitted {
    fn fitted(self, ctx: &egui::Context, width: f32) -> Self;
}

impl Fitted for egui::Window<'_> {
    fn fitted(self, ctx: &egui::Context, width: f32) -> Self {
        let room = room(ctx);
        self.default_width(width.min(room.x))
            .max_width(room.x)
            .max_height(room.y)
            .constrain_to(ctx.content_rect())
    }
}

pub fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}
pub fn bevel(ui: &egui::Ui, rect: Rect) {
    let light = if ui.visuals().dark_mode {
        Color32::from_white_alpha(45)
    } else {
        Color32::from_white_alpha(180)
    };
    let shadow = Color32::from_black_alpha(65);
    ui.painter().line_segment(
        [rect.left_bottom(), rect.left_top()],
        Stroke::new(1.0_f32, light),
    );
    ui.painter().line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0_f32, light),
    );
    ui.painter().line_segment(
        [rect.right_top(), rect.right_bottom()],
        Stroke::new(1.0_f32, shadow),
    );
    ui.painter().line_segment(
        [rect.right_bottom(), rect.left_bottom()],
        Stroke::new(1.0_f32, shadow),
    );
}
/// The app's mark: a set, switched on.
pub fn monitor(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(25., 23.), egui::Sense::hover());
    let look = theme::look(ui.ctx());
    let ink = ui.visuals().text_color();
    let painter = ui.painter();
    let cabinet = Rect::from_min_size(r.min, egui::vec2(24., 17.));
    painter.rect(
        cabinet,
        3.,
        look.surround.well,
        Stroke::new(1.0_f32, ink),
        egui::StrokeKind::Middle,
    );
    let screen = cabinet.shrink(3.);
    let lit = &look.light;
    light::halo(painter, screen, lit.halo, 8., lit.strength, look.dark);
    gradient(
        painter,
        screen,
        crate::meter::blend(lit.halo, lit.core, 0.75),
        lit.halo,
    );
    for y in [2., 5., 8.] {
        painter.hline(
            screen.x_range(),
            screen.top() + y,
            Stroke::new(1., Color32::from_black_alpha(45)),
        );
    }
    painter.line_segment(
        [r.min + egui::vec2(12., 17.), r.min + egui::vec2(12., 22.)],
        Stroke::new(2.0_f32, ink),
    );
    painter.line_segment(
        [r.min + egui::vec2(6., 22.), r.min + egui::vec2(18., 22.)],
        Stroke::new(2.0_f32, ink),
    );
}

/// The app's name, in the theme's lettering and lit by its light.
pub fn title(ui: &mut egui::Ui) {
    let look = theme::look(ui.ctx());
    let font = theme::heading(ui.ctx(), 19.);
    let name = "CRTSim Renderer";
    let galley = ui.painter().layout_no_wrap(name.into(), font, look.text);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 4., ui.spacing().interact_size.y),
        egui::Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, name));
    let pos = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.);
    let (core, how) = if look.dark {
        (look.light.core, look.light.strength)
    } else {
        (look.text, 0.)
    };
    light::text(ui.painter(), pos, &galley, core, look.light.halo, how);
}

/// The toolbar's ground, along the top of the window, with a line of light along its foot on a
/// theme that is lit.
pub fn toolbar(ui: &egui::Ui, look: &Look) {
    let rect = ui.max_rect().expand2(egui::vec2(8., 2.));
    let painter = ui.painter();
    gradient(painter, rect, look.bar[0], look.bar[1]);
    if look.plates == Plate::Pinstriped {
        let mut y = rect.top() + 4.;
        while y < rect.bottom() - 3. {
            painter.hline(rect.x_range(), y, Stroke::new(1., Color32::WHITE));
            painter.hline(
                rect.x_range(),
                y + 1.,
                Stroke::new(1., Color32::from_black_alpha(28)),
            );
            y += 4.;
        }
    }
    let foot = Rect::from_x_y_ranges(rect.x_range(), rect.bottom() - 1.5..=rect.bottom());
    if look.light.strength > 0.9 {
        light::halo(painter, foot, look.light.halo, 12., 1., true);
        painter.rect_filled(foot, 0., blend(look.light.halo, look.light.core, 0.7));
    } else {
        painter.rect_filled(foot, 0., look.border);
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(
                1.,
                Color32::from_white_alpha(if look.dark { 30 } else { 170 }),
            ),
        );
    }
}

/// The app's version, in the status bar's far corner.
pub fn version(ui: &mut egui::Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.weak(concat!("v", env!("CARGO_PKG_VERSION")));
    });
}

/// The lamp that says a live input or a watched folder is on.
pub fn on_air(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(12., 16.), egui::Sense::hover());
    let red = Color32::from_rgb(255, 72, 84);
    // It stands on the picture's surround, which is dark in every theme.
    light::pool(ui.painter(), r.center(), 17., red, 0.8);
    ui.painter().circle_filled(r.center(), 4.0_f32, red);
    ui.painter()
        .circle_filled(r.center(), 2., Color32::from_rgb(255, 226, 222));
    ui.colored_label(red, egui::RichText::new("LIVE").strong().small());
}

pub fn status_light(ui: &mut egui::Ui, busy: bool, error: bool) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(12., 16.), egui::Sense::hover());
    let color = if error {
        Color32::from_rgb(235, 105, 120)
    } else if busy {
        Color32::from_rgb(234, 189, 96)
    } else {
        Color32::from_rgb(90, 216, 153)
    };
    let look = theme::look(ui.ctx());
    let bulb = Rect::from_center_size(r.center(), egui::Vec2::splat(8.));
    light::halo(
        ui.painter(),
        bulb,
        color,
        8.,
        look.light.strength,
        look.dark,
    );
    ui.painter().circle(
        r.center(),
        5.0_f32,
        color,
        Stroke::new(1.0_f32, Color32::from_black_alpha(100)),
    );
    ui.painter().circle_filled(
        r.center() + egui::vec2(-0.5, -0.5),
        2.2_f32,
        Color32::from_white_alpha(170),
    );
}

/// A section of settings: a plate screwed to the panel, whose header opens it, with a lamp that
/// lights while any setting in it differs from the preset.
pub struct Section<'a> {
    title: &'a str,
    open: bool,
    changes: bool,
    differs: Option<bool>,
}
impl<'a> Section<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            open: false,
            changes: false,
            differs: None,
        }
    }
    /// Whether a setting in the section differs from the preset, which its lamp shows.
    pub fn differs(mut self, differs: bool) -> Self {
        self.differs = Some(differs);
        self
    }
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    /// Holding only changed settings: open, and opened or closed apart from the section with
    /// every setting, so turning Changed only off leaves the sections as they were.
    pub fn changes(mut self, changes: bool) -> Self {
        self.changes = changes;
        self
    }
    pub fn show<R>(self, ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) {
        let look = theme::look(ui.ctx());
        // The plate goes behind its contents, once they say how large it is.
        let under = ui.painter().add(Shape::Noop);
        let mut openness = 0.;
        let mut header_rect = Rect::NOTHING;
        let response = egui::Frame::NONE.inner_margin(7.).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let title = egui::RichText::new(self.title).font(theme::heading(ui.ctx(), 14.5));
            let mut header = egui::CollapsingHeader::new(title)
                .show_background(look.plates != Plate::Pinstriped)
                .default_open(self.open || self.changes);
            if self.changes {
                header = header.id_salt((self.title, "changes"));
            }
            let shown = header.show(ui, contents);
            openness = shown.openness;
            let header = shown.header_response;
            header_rect = header.rect;
            if let Some(differs) = self.differs {
                let center = header.rect.right_center() - egui::vec2(12., 0.);
                let how = ui.ctx().animate_bool_with_time(
                    header.id.with("lamp"),
                    differs,
                    crate::interface::effects(ui.ctx()).glide(),
                );
                let color = look.light.second;
                crate::widgets::lamp_light(ui, center, 4., how, color);
                if differs {
                    header.on_hover_text("Settings here differ from the preset");
                }
            }
        });
        let rect = response.response.rect;
        ui.painter()
            .set(under, Shape::Vec(look.plates.under(ui, rect, look)));
        look.plates.over(ui, rect, look);
        if look.plates == Plate::Pinstriped {
            let named = ui.painter().layout_no_wrap(
                self.title.into(),
                theme::heading(ui.ctx(), 14.5),
                look.text,
            );
            let left = header_rect.left() + 32. + named.size().x;
            pinstripes(
                ui.painter(),
                Rect::from_x_y_ranges(
                    left..=header_rect.right() - 24.,
                    header_rect.center().y - 5.5..=header_rect.center().y + 6.,
                ),
                look,
            );
        }
        // An open section is lit down its edge.
        if openness > 0. && look.light.strength > 0.9 {
            let edge = Rect::from_min_size(
                rect.left_top() + egui::vec2(1., 8.),
                egui::vec2(2., (rect.height() - 16.).max(1.)),
            );
            light::halo(ui.painter(), edge, look.light.halo, 9., openness, true);
            let core = blend(look.light.halo, look.light.core, 0.7);
            ui.painter()
                .rect_filled(edge, 1., core.gamma_multiply(openness));
        }
    }
}

/// What a theme's plates, which hold the sections of settings, are made of.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Plate {
    /// Flat paint with a hard shadow, and red blotches in the shadow.
    Blotched,
    /// Flat paint with a hard shadow, outlined in ink.
    Inked,
    /// Rounded, with a pale upper half.
    Soft,
    /// A sheet of paper taped down at its corners.
    Taped,
    /// Steel, screwed down at its corners.
    Screwed,
    /// Moulded and glossy along the top.
    Glossy,
    /// Bevelled grey, with lines across its header.
    Pinstriped,
}

impl Plate {
    /// What goes behind the plate's contents.
    fn under(self, ui: &egui::Ui, rect: Rect, look: &Look) -> Vec<Shape> {
        let round = f32::from(look.corner);
        let body = |fill: Color32, stroke: Stroke| {
            Shape::from(egui::epaint::RectShape::new(
                rect,
                round,
                fill,
                stroke,
                egui::StrokeKind::Inside,
            ))
        };
        let line = Stroke::new(1., look.border);
        match self {
            Self::Blotched => {
                // Thin enough for the light under the panel to show through.
                let mut shapes = vec![body(look.plate.gamma_multiply(0.72), Stroke::NONE)];
                let shadow = Color32::from_rgb(18, 9, 30).gamma_multiply(0.55);
                shapes.extend(scene::cel_shadow(ui.ctx(), rect, shadow, true));
                shapes.push(body(Color32::TRANSPARENT, line));
                shapes
            }
            Self::Inked => {
                let ink = Stroke::new(1.6, Color32::from_rgb(8, 11, 44));
                let mut shapes = vec![body(look.plate.gamma_multiply(0.82), Stroke::NONE)];
                let shadow = Color32::from_rgb(20, 22, 92).gamma_multiply(0.5);
                let inner = rect.shrink(1.5);
                shapes.extend(scene::cel_shadow(ui.ctx(), inner, shadow, false));
                shapes.push(Shape::line_segment(
                    [
                        inner.left_top() + egui::vec2(round, 1.),
                        inner.right_top() + egui::vec2(-round, 1.),
                    ],
                    Stroke::new(1., Color32::from_white_alpha(70)),
                ));
                shapes.push(body(Color32::TRANSPARENT, ink));
                shapes
            }
            Self::Soft | Self::Glossy => {
                let shine = if self == Self::Soft { 90 } else { 200 };
                let upper = Rect::from_min_size(
                    rect.min + egui::vec2(1., 1.),
                    egui::vec2(rect.width() - 2., 17.),
                );
                vec![
                    body(look.plate, line),
                    Shape::rect_filled(upper, round - 1., Color32::from_white_alpha(shine)),
                ]
            }
            Self::Taped => vec![
                Shape::from(
                    egui::epaint::RectShape::filled(
                        rect.translate(egui::vec2(1., 2.)),
                        0.,
                        Color32::from_black_alpha(45),
                    )
                    .with_blur_width(5.),
                ),
                body(look.plate, line),
            ],
            Self::Screwed | Self::Pinstriped => vec![body(look.plate, line)],
        }
    }

    /// What goes over the plate's edges and corners.
    fn over(self, ui: &egui::Ui, rect: Rect, look: &Look) {
        match self {
            Self::Screwed => {
                bevel(ui, rect);
                screws(ui, rect);
            }
            Self::Pinstriped => bevel(ui, rect),
            Self::Taped => {
                let tape = Color32::from_rgb(226, 211, 150).gamma_multiply(0.62);
                for (corner, turn) in [(rect.left_top(), -0.7_f32), (rect.right_top(), 0.7)] {
                    let along = 11. * egui::Vec2::angled(turn);
                    let across = 4.5 * egui::Vec2::angled(turn + std::f32::consts::FRAC_PI_2);
                    ui.painter().add(Shape::convex_polygon(
                        vec![
                            corner - along - across,
                            corner + along - across,
                            corner + along + across,
                            corner - along + across,
                        ],
                        tape,
                        Stroke::NONE,
                    ));
                }
            }
            Self::Blotched => {
                // A crosspiece at each side where a wire would come in.
                let mark = Stroke::new(1., look.light.halo.gamma_multiply(0.6));
                for x in [rect.left(), rect.right()] {
                    ui.painter()
                        .hline(x - 3.5..=x + 3.5, rect.top() + 0.5, mark);
                }
            }
            Self::Inked | Self::Soft | Self::Glossy => {}
        }
    }
}

/// The lines across a classic title bar.
fn pinstripes(painter: &egui::Painter, rect: Rect, look: &Look) {
    if rect.width() <= 0. {
        return;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.hline(rect.x_range(), y, Stroke::new(1., Color32::WHITE));
        painter.hline(
            rect.x_range(),
            y + 1.,
            Stroke::new(1., look.border.gamma_multiply(0.8)),
        );
        y += 3.;
    }
}

/// Small round screw heads in the corners of a plate.
fn screws(ui: &egui::Ui, rect: Rect) {
    let visuals = ui.visuals();
    let head = blend(visuals.faint_bg_color, visuals.text_color(), 0.3);
    let slot = Stroke::new(1., visuals.faint_bg_color);
    for corner in [
        rect.left_top() + egui::vec2(3.5, 3.5),
        rect.right_top() + egui::vec2(-3.5, 3.5),
        rect.left_bottom() + egui::vec2(3.5, -3.5),
        rect.right_bottom() + egui::vec2(-3.5, -3.5),
    ] {
        ui.painter().circle_filled(corner, 1.8, head);
        ui.painter().line_segment(
            [corner - egui::vec2(1., 1.), corner + egui::vec2(1., 1.)],
            slot,
        );
    }
}

/// Colours the controls around the picture for its surround, which stays dark in every theme.
pub fn preview_style(ui: &mut egui::Ui) {
    let look = theme::look(ui.ctx());
    let around = &look.surround;
    let v = ui.visuals_mut();
    v.override_text_color = Some(around.text);
    v.extreme_bg_color = around.well;
    v.faint_bg_color = around.button;
    v.widgets.noninteractive.fg_stroke.color = around.text;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, around.border);
    for (w, fill) in [
        (&mut v.widgets.inactive, around.button),
        (&mut v.widgets.hovered, around.hovered),
        (&mut v.widgets.active, around.chosen),
        (&mut v.widgets.open, around.hovered),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.fg_stroke.color = around.text;
        w.bg_stroke = Stroke::new(1.0_f32, around.border);
    }
    v.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, look.accent);
    v.selection.bg_fill = around.chosen;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
}

/// Puts `contents`, the controls under the picture, on a dark desk of their own, so that they
/// read over whatever scenery is behind them.
pub fn desk(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    let under = ui.painter().add(Shape::Noop);
    let rect = ui.scope(contents).response.rect;
    if rect.height() < 1. {
        return;
    }
    let look = theme::look(ui.ctx());
    ui.painter().set(
        under,
        Shape::rect_filled(
            rect.expand2(egui::vec2(6., 4.)),
            f32::from(look.corner),
            look.surround.fill.gamma_multiply(0.86),
        ),
    );
}

/// A chip of a theme's colours, for choosing it by: its panel, its picture's surround and its
/// light.
pub fn swatch(ui: &mut egui::Ui, look: &Look) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(40., 16.), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0., look.panel);
    let (_, right) = rect.split_left_right_at_fraction(0.45);
    painter.rect_filled(right, 0., look.surround.fill);
    let lamp = right.center();
    light::pool(&painter, lamp, 11., look.light.halo, 1.);
    painter.circle_filled(lamp, 3., blend(look.accent, look.light.core, 0.5));
    ui.painter().rect_stroke(
        rect,
        0.,
        ui.visuals().window_stroke,
        egui::StrokeKind::Outside,
    );
}

/// Where a tool window sits on screen, remembered between runs.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Placement {
    /// Outer position, including decorations, as `with_position` expects.
    pub position: [f32; 2],
    /// Inner size, excluding decorations, as `with_inner_size` expects.
    pub size: [f32; 2],
}

/// Remembered geometry and behavior for one tool window.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ToolWindow {
    /// Applied when the window opens, then left alone. egui turns a changed builder value
    /// into a move/resize command, so rewriting this every frame would fight the user
    /// dragging or resizing the window.
    pub placement: Option<Placement>,
    /// Keep the window above the main one.
    pub on_top: bool,
    /// Where the window actually is now; folded into `placement` only when saving.
    /// Only `tool_window` should write this: feeding it back in while the window is open
    /// would make the builder fight the drag it just observed.
    #[serde(skip)]
    pub(crate) live: Option<Placement>,
}
impl ToolWindow {
    /// The state worth writing to disk: where the window ended up, not where it opened.
    pub fn to_save(self) -> Self {
        Self {
            placement: self.live.or(self.placement),
            on_top: self.on_top,
            live: None,
        }
    }
}

/// Shows a tool window (gallery, etc.) as its own native window so it can be moved anywhere,
/// including beside or outside the app, keeping the preview unobstructed. `window` carries the
/// remembered placement and keep-on-top choice in, and the live placement back out.
/// If viewports are embedded (unsupported platform or screenshot smoke tests), it falls back to
/// an in-app window that may cover the whole app instead of only the preview area.
/// Returns `false` once the user closes it.
pub fn tool_window(
    ctx: &egui::Context,
    title: &str,
    default_size: [f32; 2],
    window: &mut ToolWindow,
    contents: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(window.placement.map_or(default_size, |p| p.size))
        .with_min_inner_size([320., 240.])
        .with_window_level(if window.on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        });
    if let Some(placement) = window.placement {
        builder = builder.with_position(placement.position);
    }
    let mut on_top = window.on_top;
    let mut live = None;
    // egui calls this once a frame, so the contents, which are drawn once, are taken.
    let mut contents = Some(contents);
    let id = egui::ViewportId::from_hash_of(title);
    // Its first frame makes its surface, which fails for good if the worker submits work
    // meanwhile. One already open keeps its surface: see `native::tolerate_busy_reconfigure`.
    let opening = ctx.input(|i| !i.raw.viewports.contains_key(&id));
    let held = opening.then(crtsim_core::hold_submissions);
    let open = ctx.show_viewport_immediate(id, builder, |ui, class| {
        let ctx = ui.ctx().clone();
        if class == egui::ViewportClass::EmbeddedWindow {
            // An in-app window already floats above the panels, so keep-on-top has
            // nothing to do and no native geometry to remember.
            let mut open = true;
            egui::Window::new(title)
                .open(&mut open)
                .default_height(default_size[1].min(room(&ctx).y))
                .fitted(&ctx, default_size[0])
                .show(&ctx, |ui| contents.take().map(|contents| contents(ui)));
            open
        } else {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.checkbox(&mut on_top, "Keep on top")
                    .on_hover_text("Keep this window above the main window");
                ui.separator();
                if let Some(contents) = contents.take() {
                    contents(ui);
                }
            });
            live = ctx.input(|i| {
                let info = i.viewport();
                Some(Placement {
                    position: info.outer_rect?.min.into(),
                    size: info.inner_rect?.size().into(),
                })
            });
            !ctx.input(|i| i.viewport().close_requested())
        }
    });
    drop(held);
    window.on_top = on_top;
    if live.is_some() {
        window.live = live;
    }
    if !open {
        // Folding the live geometry in on close means reopening the window in this same
        // session brings it back to where it was, not to where it first appeared.
        *window = window.to_save();
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_placement_is_where_the_window_ended_up() {
        let opened_at = Placement {
            position: [10., 20.],
            size: [600., 500.],
        };
        let dragged_to = Placement {
            position: [700., 300.],
            size: [640., 480.],
        };
        // Nothing to remember yet: the window has never been placed.
        assert_eq!(ToolWindow::default().to_save().placement, None);
        // Opened but never moved: keep what it opened with.
        let untouched = ToolWindow {
            placement: Some(opened_at),
            on_top: true,
            live: None,
        };
        assert_eq!(untouched.to_save().placement, Some(opened_at));
        assert!(untouched.to_save().on_top);
        // Moved: the live geometry wins, and is not fed back as an opening placement.
        let moved = ToolWindow {
            placement: Some(opened_at),
            on_top: false,
            live: Some(dragged_to),
        };
        assert_eq!(moved.to_save().placement, Some(dragged_to));
        assert_eq!(moved.to_save().live, None);
    }
}
