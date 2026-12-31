//! What a television shows between channels when nobody is playing: seven pictures, each for
//! fifteen seconds, to go under the title screen's static (`Config::static_title`), which
//! covers one picture giving way to the next.
//!
//! Super Win the Game's title screen does this with seven pictures of its own, which are its
//! content and are not here. These are drawn in this module and are original: wires at dusk, a
//! city at night, a ringed planet, a reef, a torchlit hall, a mountain lake, and the video test
//! card's robot. They are 256x224, in few colours and dithered, as a 16-bit console's were, and
//! drawn with integers only, so they are the same on every platform.
use crate::test_clip::{self, dithered, Canvas, Rgb, HEIGHT, WIDTH};
use image::RgbaImage;

/// How many pictures there are.
pub const PICTURES: usize = 7;
/// Seconds each picture's turn lasts: the title screen's cycle.
pub const CYCLE: u32 = 15;
/// Frames per second.
pub const FPS: u32 = 60;
/// Frames until the pictures start over.
pub const FRAMES: u64 = PICTURES as u64 * CYCLE as u64 * FPS as u64;

/// Frame `index` of the pictures taking turns; any index, as they repeat.
pub fn frame(index: u64) -> RgbaImage {
    picture((index / u64::from(CYCLE * FPS)) as usize)
}

/// Picture `n`; any number, as they repeat.
pub fn picture(n: usize) -> RgbaImage {
    let mut canvas = Canvas(RgbaImage::new(WIDTH as u32, HEIGHT as u32));
    match n % PICTURES {
        0 => wires(&mut canvas),
        1 => city(&mut canvas),
        2 => planet(&mut canvas),
        3 => reef(&mut canvas),
        4 => hall(&mut canvas),
        5 => lake(&mut canvas),
        _ => return test_clip::frame(250),
    }
    canvas.0
}

/// A number from 0 to 255 that looks picked at random, the same each time for `a` and `b`.
fn scattered(a: i32, b: i32) -> i32 {
    let mut h = (a as u32).wrapping_mul(0x8da6_b343) ^ (b as u32).wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    ((h ^ (h >> 15)) & 255) as i32
}

/// Rows `from` to `to` in bands of `colors`, each dithering into the next all the way down.
fn bands(canvas: &mut Canvas, from: i32, to: i32, colors: &[Rgb]) {
    let steps = (colors.len() as i32 - 1).max(1);
    for y in from..to {
        let along = (y - from) * steps * 16 / (to - from).max(1);
        let (band, into) = (along / 16, along % 16);
        for x in 0..WIDTH {
            let next = i32::from(dithered(x, y, into));
            let color = (band + next).min(steps) as usize;
            canvas.put(x, y, colors[color.min(colors.len() - 1)]);
        }
    }
}

fn fill(canvas: &mut Canvas, [x, y, w, h]: [i32; 4], color: Rgb) {
    for py in y..y + h {
        for px in x..x + w {
            canvas.put(px, py, color);
        }
    }
}

/// A disc coloured by `color` from each point's place about its centre; none leaves it out.
fn disc(
    canvas: &mut Canvas,
    (cx, cy): (i32, i32),
    radius: i32,
    color: impl Fn(i32, i32) -> Option<Rgb>,
) {
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy <= radius * radius {
                if let Some(color) = color(dx, dy) {
                    canvas.put(cx + dx, cy + dy, color);
                }
            }
        }
    }
}

/// Light around a point, fading out in dither to `radius`.
fn glow(canvas: &mut Canvas, (cx, cy): (i32, i32), radius: i32, color: Rgb) {
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let away = dx * dx + dy * dy;
            let level = 14 - away * 14 / (radius * radius).max(1);
            if away <= radius * radius && dithered(cx + dx, cy + dy, level) {
                canvas.put(cx + dx, cy + dy, color);
            }
        }
    }
}

/// Wires sagging between poles over low roofs, against a sun going down.
fn wires(canvas: &mut Canvas) {
    bands(
        canvas,
        0,
        190,
        &[
            [40, 24, 88],
            [88, 32, 120],
            [168, 48, 120],
            [232, 88, 88],
            [255, 152, 80],
            [255, 216, 128],
        ],
    );
    let sun = (168, 128);
    glow(canvas, sun, 74, [255, 184, 112]);
    disc(canvas, sun, 40, |_, dy| {
        // Bars of cloud across its lower half, wider towards the bottom.
        let cloud = dy > 4 && (dy - 4) % 9 < 1 + dy / 10;
        (!cloud).then_some(if dy < -6 {
            [255, 248, 208]
        } else {
            [255, 232, 152]
        })
    });
    let (dark, roof): (Rgb, Rgb) = ([24, 12, 48], [44, 20, 72]);
    fill(canvas, [0, 190, WIDTH, 16], roof);
    for house in 0..9 {
        let left = house * 31 - 8;
        let wide = 24 + scattered(house, 3) % 10;
        let top = 186 - scattered(house, 9) % 16;
        fill(canvas, [left, top, wide, HEIGHT - top], roof);
        for row in 0..7 {
            fill(
                canvas,
                [
                    left + 6 - row,
                    top - 7 + row,
                    (wide - 12 + row * 2).max(1),
                    1,
                ],
                dark,
            );
        }
        if scattered(house, 5) % 3 != 0 {
            fill(canvas, [left + 7, top + 6, 5, 5], [255, 216, 96]);
            fill(canvas, [left + 9, top + 6, 1, 5], roof);
        }
    }
    bands(canvas, 206, HEIGHT, &[dark, [12, 8, 28]]);
    let poles = [(-46, 62), (54, 40), (206, 24), (330, 40)];
    for pair in poles.windows(2) {
        let ((x0, top0), (x1, top1)) = (pair[0], pair[1]);
        for (wire, sag) in [(0, 14), (1, 18), (2, 16), (3, 24)] {
            let span = x1 - x0;
            for step in 0..=span {
                let (y0, y1) = (top0 + wire * 7, top1 + wire * 7);
                let drop = 4 * sag * step * (span - step) / (span * span);
                canvas.put(x0 + step, y0 + (y1 - y0) * step / span + drop, dark);
            }
        }
    }
    for (x, top) in poles {
        fill(canvas, [x - 2, top - 8, 4, HEIGHT], dark);
        for arm in 0..3 {
            fill(canvas, [x - 13 + arm, top + arm * 7, 26 - arm * 2, 2], dark);
            for insulator in [-12, 10] {
                fill(canvas, [x + insulator + arm, top - 3 + arm * 7, 2, 3], dark);
            }
        }
    }
    // The transformer on the nearest pole.
    fill(canvas, [209, 52, 9, 16], dark);
}

/// Rows of buildings with a few windows still lit, a moon, and the river under them.
fn city(canvas: &mut Canvas) {
    let water = 176;
    bands(
        canvas,
        0,
        water,
        &[[8, 8, 32], [12, 16, 56], [24, 32, 96], [56, 56, 136]],
    );
    for star in 0..70 {
        let (x, y) = (scattered(star, 1), scattered(star, 2) / 2);
        let color = [[120, 128, 200], [248, 248, 255]][(star % 3 == 0) as usize];
        canvas.put(x, y, color);
    }
    disc(canvas, (56, 44), 19, |dx, dy| {
        let sea = (dx + 6) * (dx + 6) + (dy - 3) * (dy - 3) < 30
            || (dx - 7).pow(2) + (dy + 6).pow(2) < 14;
        Some(if sea {
            [208, 208, 192]
        } else {
            [248, 248, 224]
        })
    });
    for (row, (body, lit)) in [
        ([20, 24, 72], [96, 104, 176]),
        ([12, 12, 44], [255, 200, 88]),
        ([4, 4, 20], [120, 240, 255]),
    ]
    .into_iter()
    .enumerate()
    {
        let row = row as i32;
        let mut left = -row * 7;
        let mut building = 0;
        while left < WIDTH {
            let wide = 18 + scattered(building, row + 20) % 20;
            let top = 64 + row * 34 + scattered(building, row + 30) % 34;
            fill(canvas, [left, top, wide, water - top], body);
            if building % 3 == 1 {
                fill(canvas, [left + wide / 2, top - 12, 1, 12], body);
                if row > 0 {
                    canvas.put(left + wide / 2, top - 13, [255, 40, 48]);
                }
            }
            for wy in (top + 4..water - 5).step_by(6) {
                for wx in (left + 3..left + wide - 3).step_by(5) {
                    if scattered(wx + row * 97, wy) < 92 {
                        fill(canvas, [wx, wy, 2, 3], lit);
                    }
                }
            }
            left += wide + 2;
            building += 1;
        }
    }
    // The river gives the picture back upside down, broken into ripples.
    for y in water..HEIGHT {
        let depth = y - water;
        let from = water - 1 - depth * 2;
        for x in 0..WIDTH {
            let shift = (scattered(y / 2, 8) % 5 - 2) * depth / 16;
            let seen = canvas
                .0
                .get_pixel((x + shift).clamp(0, WIDTH - 1) as u32, from as u32)
                .0;
            let ripple = scattered(x / 9 + y * 3, 77) < 40;
            let color = if ripple {
                [16, 20, 64]
            } else {
                [seen[0] / 2, seen[1] / 2 + 6, seen[2] / 2 + 28]
            };
            canvas.put(x, y, color);
        }
    }
}

/// A ringed planet, its moon, and a small ship on its way.
fn planet(canvas: &mut Canvas) {
    fill(canvas, [0, 0, WIDTH, HEIGHT], [4, 2, 16]);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            // A band of gas across the sky.
            let away = (y - 190 + x * 3 / 5).abs();
            let level = 7 - away / 9 + scattered(x / 12, y / 12) % 4 - 2;
            if dithered(x, y, level) {
                canvas.put(x, y, [44, 16, 76]);
            }
        }
    }
    for star in 0..150 {
        let (x, y) = (scattered(star, 11), scattered(star, 12) * HEIGHT / 256);
        let color = [[104, 96, 168], [184, 200, 255], [255, 255, 255]][(star % 3) as usize];
        canvas.put(x, y, color);
        if star % 25 == 0 {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                canvas.put(x + dx, y + dy, [120, 136, 216]);
            }
        }
    }
    let centre = (150, 108);
    let radius = 52;
    let ring = |canvas: &mut Canvas, front: bool| {
        for dy in -36..=36_i32 {
            for dx in -112..=112_i32 {
                // An ellipse lying at an angle, seen four times as wide as it is tall.
                let (u, v) = (dx * 15 + dy * 4, dy * 15 - dx * 4);
                let away = (u * u + v * v * 16) / 256;
                let shade = match away {
                    3900..=5200 => [232, 192, 136],
                    5400..=6800 => [184, 128, 120],
                    7000..=8600 => [120, 80, 112],
                    _ => continue,
                };
                if (v > 0) == front && (away / 160 % 3 != 0 || dithered(dx, dy, 8)) {
                    canvas.put(centre.0 + dx, centre.1 + dy, shade);
                }
            }
        }
    };
    ring(canvas, false);
    let stripes: [Rgb; 5] = [
        [255, 208, 144],
        [240, 144, 96],
        [208, 88, 96],
        [136, 48, 104],
        [56, 20, 72],
    ];
    disc(canvas, centre, radius, |dx, dy| {
        let light = (dx * 3 + dy * 3 + 5 * radius / 2).max(0) * 48 / (5 * radius);
        let storm = scattered((dy + dx / 14) / 5, 40) % 14;
        let level = (light + storm).clamp(0, 63);
        let (band, into) = (level / 16, level % 16);
        let next = i32::from(dithered(dx, dy, into));
        Some(stripes[(band + next).min(4) as usize])
    });
    ring(canvas, true);
    disc(canvas, (46, 58), 13, |dx, dy| {
        let level = (dx + dy + 14) * 16 / 20;
        Some(if dithered(dx, dy, level) {
            [56, 72, 120]
        } else {
            [184, 208, 232]
        })
    });
    // The ship: a body, a fin, a window and its flame, going up and to the right.
    for step in 0..16 {
        let (x, y) = (44 + step, 186 - step / 2);
        fill(
            canvas,
            [x, y, 2, 5 - (step - 6).max(0) / 3],
            [224, 232, 248],
        );
    }
    fill(canvas, [42, 183, 4, 9], [232, 56, 80]);
    fill(canvas, [53, 182, 3, 2], [64, 200, 255]);
    for step in 0..12 {
        let color = if step < 4 {
            [255, 248, 192]
        } else {
            [255, 136, 48]
        };
        if dithered(step, step / 2, 14 - step) {
            fill(canvas, [41 - step, 188 + step / 2, 2, 2], color);
        }
    }
}

/// A reef: light coming down through the water on coral, weed and fish.
fn reef(canvas: &mut Canvas) {
    bands(
        canvas,
        0,
        HEIGHT,
        &[
            [120, 240, 240],
            [48, 184, 232],
            [24, 120, 216],
            [16, 64, 168],
            [12, 28, 104],
        ],
    );
    for (left, wide) in [(20, 16), (70, 26), (138, 14), (190, 30)] {
        for y in 0..170 {
            for x in 0..wide + y / 8 {
                if dithered(x, y, 7 - y / 26) {
                    canvas.put(left + x - y / 3, y, [160, 244, 255]);
                }
            }
        }
    }
    for x in 0..WIDTH {
        let top = 198 - scattered(x / 16, 50) % 5 - (x % 40 - 20).abs() / 5;
        for y in top..HEIGHT {
            let color = if y == top || dithered(x, y, 9 - (y - top)) {
                [240, 216, 152]
            } else {
                [168, 136, 128]
            };
            canvas.put(x, y, color);
        }
    }
    // Branching coral, each branch a run of discs that thins as it rises.
    for (index, (root, color, dark)) in [
        (34, [255, 88, 120], [168, 32, 88]),
        (112, [255, 168, 64], [192, 80, 40]),
        (214, [216, 104, 248], [112, 40, 168]),
    ]
    .into_iter()
    .enumerate()
    {
        for branch in -2..=2_i32 {
            for step in 0..24 {
                let sway = scattered(step / 6 + index as i32 * 9, branch + 60) % 5 - 2;
                let x = root + branch * step / 3 + sway;
                let radius = 4 - step / 7;
                disc(canvas, (x, 198 - step * 2), radius, |dx, _| {
                    Some(if dx >= radius - 1 { dark } else { color })
                });
            }
        }
    }
    for weed in 0..9 {
        let root = 66 + weed * 9 + if weed > 4 { 70 } else { 0 };
        for step in 0..34 + scattered(weed, 70) % 24 {
            let sway = [0, 1, 2, 2, 1, 0, -1, -1][((step / 4 + weed) % 8) as usize];
            fill(canvas, [root + sway, 204 - step, 3, 1], [32, 160, 104]);
            canvas.put(root + sway, 204 - step, [120, 232, 128]);
        }
    }
    let fish = [
        (54, 78, 1, [255, 224, 72]),
        (76, 92, 1, [255, 224, 72]),
        (46, 98, 1, [255, 224, 72]),
        (184, 118, -1, [255, 96, 72]),
        (158, 60, -1, [248, 248, 255]),
    ];
    for (cx, cy, way, color) in fish {
        for dx in -9..=9_i32 {
            let half = 5 - dx * dx / 17;
            for dy in -half..=half {
                let stripe = [-2, 3].contains(&(dx * way));
                canvas.put(cx + dx, cy + dy, if stripe { [24, 32, 96] } else { color });
            }
        }
        for tail in 0..6 {
            fill(
                canvas,
                [cx - way * (10 + tail), cy - tail, 1, tail * 2 + 1],
                color,
            );
        }
        canvas.put(cx + way * 6, cy - 1, [16, 16, 48]);
    }
    for bubble in 0..14 {
        let (x, y) = (
            scattered(bubble, 80),
            30 + scattered(bubble, 81) * 150 / 256,
        );
        for (dx, dy) in [
            (0, -2),
            (1, -2),
            (-1, 0),
            (-1, -1),
            (2, 0),
            (2, -1),
            (0, 1),
            (1, 1),
        ] {
            canvas.put(x + dx, y + dy, [200, 248, 255]);
        }
    }
}

/// A stone hall with two torches, a carpet, and a door left ajar on something bright.
fn hall(canvas: &mut Canvas) {
    let floor = 164;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let lights = [(64, 84), (192, 84)];
            let near = lights
                .iter()
                .map(|(lx, ly)| (x - lx) * (x - lx) + (y - ly) * (y - ly))
                .min()
                .unwrap_or(0);
            let level = 40 - near / 150;
            let palette: [Rgb; 4] = [[16, 12, 32], [44, 32, 60], [96, 64, 72], [168, 112, 80]];
            // Stones two rows' offset from each other, and a floor of tiles in perspective.
            let (seam, shine) = if y < floor {
                let course = y / 14;
                let across = (x + course % 2 * 14).rem_euclid(28);
                (y % 14 == 0 || across == 0, y % 14 == 1 || across == 1)
            } else {
                let depth = y - floor + 6;
                let across = (x - 128) * 40 / depth;
                let along = 900 / depth;
                (across.rem_euclid(40) < 2 || along % 9 == 0, false)
            };
            let level = level + if seam { -16 } else { 0 } + if shine { 6 } else { 0 };
            let level = level.clamp(0, 47);
            let next = i32::from(dithered(x, y, level % 16));
            canvas.put(x, y, palette[(level / 16 + next).min(3) as usize]);
        }
    }
    // The door: an arch, planks, and light through the gap.
    for y in 72..floor {
        for x in 100..156_i32 {
            let (dx, dy) = (x - 128, y - 100);
            if dy < 0 && dx * dx + dy * dy > 28 * 28 {
                continue;
            }
            let rim = (dx.abs() > 23) || (dy < 0 && dx * dx + dy * dy > 23 * 23);
            let color = if rim {
                [120, 104, 128]
            } else if (12..19).contains(&dx) {
                [200, 248, 255]
            } else if (dx + 24) % 8 == 0 {
                [40, 16, 16]
            } else if [92, 140].contains(&y) {
                [88, 88, 112]
            } else {
                [112, 56, 32]
            };
            canvas.put(x, y, color);
        }
    }
    for y in floor..HEIGHT {
        let depth = y - floor;
        let half = 20 + depth * 2 / 3;
        for x in 128 - half..=128 + half {
            let edge = (x - 128).abs() > half - 3;
            canvas.put(x, y, if edge { [240, 184, 64] } else { [160, 24, 48] });
        }
        // The light from the door falls along the carpet.
        for x in 140 + depth / 4..148 + depth {
            if dithered(x, y, 13 - depth / 6) {
                canvas.put(x, y, [184, 232, 248]);
            }
        }
    }
    for x in [64, 192] {
        glow(canvas, (x, 80), 30, [232, 144, 64]);
        fill(canvas, [x - 2, 88, 4, 20], [72, 48, 48]);
        fill(canvas, [x - 5, 86, 10, 4], [136, 120, 136]);
        for step in 0..16_i32 {
            let half = (5 - (step - 4).abs() / 2).max(0);
            let lean = [0, 0, 1, 1, 0, -1][(step / 3) as usize];
            fill(
                canvas,
                [x - half + lean, 85 - step, half * 2, 1],
                [255, 136, 40],
            );
            fill(
                canvas,
                [x - half / 2 + lean, 85 - step, half, 1],
                [255, 240, 144],
            );
        }
    }
}

/// Mountains with snow on them, pines, and a lake holding both upside down.
fn lake(canvas: &mut Canvas) {
    let shore = 140;
    bands(
        canvas,
        0,
        shore,
        &[
            [72, 104, 200],
            [120, 160, 232],
            [184, 208, 248],
            [255, 224, 216],
        ],
    );
    let ridge = |x: i32, peaks: &[(i32, i32)]| {
        let rough = scattered(x / 5, 90) % 5;
        peaks
            .iter()
            .map(|(at, tall)| tall - (x - at).abs() * 4 / 5)
            .max()
            .unwrap_or(0)
            + rough
    };
    for (peaks, stone, shade) in [
        (
            &[(40, 74), (120, 96), (214, 84)][..],
            [128, 136, 192],
            [96, 100, 168],
        ),
        (
            &[(-8, 66), (78, 58), (170, 72), (262, 70)][..],
            [88, 88, 144],
            [60, 56, 116],
        ),
    ] {
        for x in 0..WIDTH {
            let tall = ridge(x, peaks);
            let lit = ridge(x + 3, peaks) > tall;
            for y in shore - tall..shore {
                let deep = y - (shore - tall);
                let snow = tall > 40 && deep < (tall - 34) / 2 + scattered(x / 3, 91) % 6;
                let color = match (snow, lit) {
                    (true, true) => [255, 255, 255],
                    (true, false) => [184, 200, 240],
                    (false, true) => stone,
                    (false, false) => shade,
                };
                canvas.put(x, y, color);
            }
        }
    }
    for tree in 0..34 {
        let x = tree * 8 - 4 + scattered(tree, 95) % 6;
        let tall = 16 + scattered(tree, 96) % 18;
        for step in 0..tall {
            let half = step % 6 / 2 + step / 5;
            fill(
                canvas,
                [x - half, shore - tall + step, half * 2 + 1, 1],
                [16, 64, 72],
            );
            fill(
                canvas,
                [x - half, shore - tall + step, half, 1],
                [32, 104, 96],
            );
        }
    }
    for y in shore..HEIGHT {
        let from = shore - 1 - (y - shore) * 3 / 2;
        for x in 0..WIDTH {
            let shift = scattered(y, 97) % 3 - 1;
            let at = ((x + shift).clamp(0, WIDTH - 1) as u32, from.max(0) as u32);
            let seen = canvas.0.get_pixel(at.0, at.1).0;
            let band = y % 7 == 0 && scattered(x / 14, y) < 120;
            let color = if band {
                [216, 236, 255]
            } else {
                [
                    seen[0] / 4 * 2 + 12,
                    seen[1] / 4 * 3 + 12,
                    seen[2] / 4 * 3 + 40,
                ]
            };
            canvas.put(x, y, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_different_pictures_take_turns_of_a_cycle_each() {
        let pictures: Vec<_> = (0..PICTURES).map(picture).collect();
        for (n, picture) in pictures.iter().enumerate() {
            assert_eq!(picture.dimensions(), test_clip::SIZE);
            assert!(picture.pixels().all(|pixel| pixel.0[3] == 255), "{n}");
            assert!(!pictures[..n].contains(picture), "{n} is another again");
        }
        let turn = u64::from(CYCLE * FPS);
        assert_eq!(frame(turn - 1), pictures[0]);
        assert_eq!(frame(turn), pictures[1]);
        assert_eq!(frame(FRAMES), pictures[0]);
    }

    #[test]
    #[ignore = "writes the pictures to look at, into CRTSIM_TEST_OUTPUT or a temporary folder"]
    fn the_pictures_can_be_looked_at() {
        let folder =
            std::env::var_os("CRTSIM_TEST_OUTPUT").map_or_else(std::env::temp_dir, Into::into);
        for n in 0..PICTURES {
            picture(n)
                .save(folder.join(format!("attract-{n}.png")))
                .unwrap();
        }
    }
}
