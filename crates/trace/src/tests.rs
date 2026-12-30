//! Rays in a tiny world. Needs any Vulkan that follows rays, Mesa's lavapipe
//! will do: `FORGER_RT=1 VK_DRIVER_FILES=…/lvp_icd.json cargo test`.
//! Without FORGER_RT nothing is tried, so no graphics card starts by itself.

use super::*;

/// A flat square with its normal, in one material.
fn square(corner: [f32; 3], a: [f32; 3], b: [f32; 3], normal: [f32; 3], cell: usize) -> Vec<f32> {
    let at = |s: f32, t: f32| -> Vec<f32> {
        let mut v: Vec<f32> = (0..3).map(|k| corner[k] + a[k] * s + b[k] * t).collect();
        v.extend([(cell % 16) as f32 / 16.0 + 0.03, (cell / 16) as f32 / 8.0 + 0.06, 1.0]);
        v.extend(normal);
        v.push(0.0);
        v
    };
    [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)].concat()
}

fn half(bits: u16) -> f32 {
    let (e, m) = ((bits >> 10 & 31) as i32, (bits & 1023) as f32);
    let v = if e == 0 { m / 1024.0 * 2f32.powi(-14) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if bits >> 15 == 1 { -v } else { v }
}

fn point(out: &[u8], width: usize, x: usize, y: usize) -> [f32; 4] {
    std::array::from_fn(|k| {
        let i = ((y * width + x) * 4 + k) * 2;
        half(u16::from_le_bytes([out[i], out[i + 1]]))
    })
}

#[test]
fn shadows_and_colours() {
    if std::env::var_os("FORGER_RT").is_none() {
        eprintln!("not tried, see the top of tests.rs");
        return;
    }
    let mut t = Tracer::open(true).unwrap();
    eprintln!("on {}", t.card());
    let mut colours = [[200u8; 4]; 32];
    colours[17] = [250, 10, 10, 255];
    t.colours(&colours);
    // Ground, a roof four above its right half and a red wall at the left.
    t.put(1, &square([-20.0, 0.0, -20.0], [40.0, 0.0, 0.0], [0.0, 0.0, 40.0], [0.0, 1.0, 0.0], 0)).unwrap();
    t.put(2, &square([2.0, 4.0, -20.0], [18.0, 0.0, 0.0], [0.0, 0.0, 40.0], [0.0, 1.0, 0.0], 0)).unwrap();
    t.put(3, &square([-6.0, 0.0, -20.0], [0.0, 6.0, 0.0], [0.0, 0.0, 40.0], [1.0, 0.0, 0.0], 17)).unwrap();
    // Looks straight down from below the roof.
    let view = View {
        eye: [0.0, 3.5, 0.0],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 0.0, -1.0],
        ahead: [0.0, -1.0, 0.0],
        tan: 1.0,
        aspect: 2.0,
        sun: [0.0, 1.0, 0.0],
        sunlight: [2.0; 3],
        sky: [0.5; 3],
        bounce: [0.5; 3],
        meadow: [1.0, 1.0, 1.0, 0.0],
        foliage: [1.0, 1.0, 1.0, 0.0],
        ground: [0.0; 2],
        lamps: [[0.0; 4]; 8],
        glows: Default::default(),
    };
    let (w, h) = (128, 64);
    let mut out = Vec::new();
    for _ in 0..24 {
        out = t.picture(&view, w, h).unwrap().to_vec();
    }
    let at = |x: f32| point(&out, w as usize, ((x / 14.0 + 0.5) * w as f32) as usize, 32);
    let (open, below, red) = (at(-1.0), at(6.0), at(-5.4));
    eprintln!("open {open:?}, below the roof {below:?}, at the red wall {red:?}");
    assert!(open[3] > 0.99 && below[3] < 0.01);
    assert!(below[1] < open[1] * 0.75, "the roof takes light");
    assert!(red[0] > red[1] * 1.15, "the wall gives its colour");
    // Without the roof its shadow goes.
    t.remove(2);
    for _ in 0..30 {
        out = t.picture(&view, w, h).unwrap().to_vec();
    }
    assert!(point(&out, w as usize, 118, 32)[3] > 0.9);
    // Red glass in its place dyes the sun.
    let mut glass = square([2.0, 4.0, -20.0], [18.0, 0.0, 0.0], [0.0, 0.0, 40.0], [0.0, 2.0, 0.0], 0);
    glass.truncate(60);
    t.put_glass(4, &glass).unwrap();
    out = t.picture(&view, w, h).unwrap().to_vec();
    let dye = &out[(w * h * 8) as usize + (32 * w as usize + 118) * 4..][..4];
    assert!(dye[1] > 200 && dye[2] < 40, "{dye:?}");
}

#[test]
fn lamps_throw_shadows() {
    if std::env::var_os("FORGER_RT").is_none() {
        return;
    }
    let mut t = Tracer::open(true).unwrap();
    t.put(1, &square([-20.0, 0.0, -20.0], [40.0, 0.0, 0.0], [0.0, 0.0, 40.0], [0.0, 1.0, 0.0], 0)).unwrap();
    // A wall between the lamp at the left and the ground at the right.
    t.put(2, &square([1.0, 0.0, -20.0], [0.0, 2.0, 0.0], [0.0, 0.0, 40.0], [-1.0, 0.0, 0.0], 0)).unwrap();
    let mut lamps = [[0.0; 4]; 8];
    lamps[0] = [-1.0, 1.0, 0.0, 1.0];
    let view = View { eye: [0.0, 4.0, 0.0], right: [1.0, 0.0, 0.0], up: [0.0, 0.0, -1.0], ahead: [0.0, -1.0, 0.0], tan: 1.0, aspect: 1.0, sun: [0.0, 1.0, 0.0], lamps, ..View::default() };
    let (w, h) = (64usize, 64usize);
    let mut out = Vec::new();
    for _ in 0..24 {
        out = t.picture(&view, w as u32, h as u32).unwrap().to_vec();
    }
    let share = |x: usize| out[w * h * 8 + (32 * w + x) * 4];
    eprintln!("lamp before the wall {}, behind it {}", share(20), share(56));
    assert!(share(20) > 245 && share(56) < 10);
    // Its light comes back from the wall.
    assert!(point(&out, w, 36, 32)[0] > point(&out, w, 56, 32)[0] * 2.0);
}

#[test]
fn a_blue_light_shines_past_a_wall_only_where_it_can() {
    if std::env::var_os("FORGER_RT").is_none() {
        return;
    }
    let mut t = Tracer::open(true).unwrap();
    t.put(1, &square([-20.0, 0.0, -20.0], [40.0, 0.0, 0.0], [0.0, 0.0, 40.0], [0.0, 1.0, 0.0], 0)).unwrap();
    t.put(2, &square([1.0, 0.0, -20.0], [0.0, 2.0, 0.0], [0.0, 0.0, 40.0], [-1.0, 0.0, 0.0], 0)).unwrap();
    let mut view = View { eye: [0.0, 4.0, 0.0], right: [1.0, 0.0, 0.0], up: [0.0, 0.0, -1.0], ahead: [0.0, -1.0, 0.0], tan: 1.0, aspect: 1.0, sun: [0.0, 1.0, 0.0], ..View::default() };
    view.glows[0] = [[-1.0, 1.0, 0.0, 0.3], [0.1, 0.5, 2.0, 0.0]];
    let (w, h) = (64usize, 64usize);
    let mut out = Vec::new();
    for _ in 0..24 {
        out = t.picture(&view, w as u32, h as u32).unwrap().to_vec();
    }
    let (before, behind) = (point(&out, w, 20, 32), point(&out, w, 56, 32));
    eprintln!("blue before the wall {before:?}, behind it {behind:?}");
    assert!(before[2] > 0.8 && before[2] > before[0] * 8.0);
    assert!(behind[2] < before[2] * 0.1);
    // Without the light it is dark again, as soon as the memory fades.
    view.glows = Default::default();
    for _ in 0..200 {
        out = t.picture(&view, w as u32, h as u32).unwrap().to_vec();
    }
    assert!(point(&out, w, 20, 32)[2] < 0.05);
}

#[test]
fn a_hoop_shines_to_all_sides() {
    if std::env::var_os("FORGER_RT").is_none() {
        return;
    }
    let mut t = Tracer::open(true).unwrap();
    t.put(1, &square([-20.0, 0.0, -20.0], [40.0, 0.0, 0.0], [0.0, 0.0, 40.0], [0.0, 1.0, 0.0], 0)).unwrap();
    // A post in the middle, where a single light would be stuck.
    t.put(2, &square([-0.5, 1.5, -0.5], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 0)).unwrap();
    let mut view = View { eye: [0.0, 10.0, 0.0], right: [1.0, 0.0, 0.0], up: [0.0, 0.0, -1.0], ahead: [0.0, -1.0, 0.0], tan: 1.0, aspect: 1.0, sun: [0.0, 1.0, 0.0], ..View::default() };
    view.glows[0] = [[0.0, 1.0, 0.0, 0.2], [2.0, 0.5, 3.0, 4.0]];
    let (w, h) = (64usize, 64usize);
    let mut out = Vec::new();
    for _ in 0..48 {
        out = t.picture(&view, w as u32, h as u32).unwrap().to_vec();
    }
    // Four blocks from the middle is 13 points.
    let sides = [(45, 32), (19, 32), (32, 45), (32, 19)].map(|(x, y)| point(&out, w, x, y)[2]);
    let far = point(&out, w, 62, 62)[2];
    eprintln!("hoop {sides:?}, far {far}");
    let (low, high) = sides.iter().fold((9.0f32, 0.0f32), |(l, h), s| (l.min(*s), h.max(*s)));
    assert!(low > 1.5 && high < low * 1.25 && far < low * 0.35);
}

/// Smooth directions of a narrow ridge may point away from who looks at it.
#[test]
fn ground_that_seems_to_look_away_is_not_dark() {
    if std::env::var_os("FORGER_RT").is_none() {
        return;
    }
    let (w, h) = (32usize, 32usize);
    let lit = |ground: Vec<f32>| {
        let mut t = Tracer::open(true).unwrap();
        t.put(1, &ground).unwrap();
        // Looks down at a slant, towards smaller x.
        let view = View { eye: [4.0, 3.0, 0.0], right: [0.0, 0.0, -1.0], up: [-0.6, 0.8, 0.0], ahead: [-0.8, -0.6, 0.0], tan: 0.2, aspect: 1.0, sun: [0.0, 1.0, 0.0], sunlight: [2.0; 3], sky: [0.5; 3], bounce: [0.5; 3], ..View::default() };
        let mut out = Vec::new();
        for _ in 0..24 {
            out = t.picture(&view, w as u32, h as u32).unwrap().to_vec();
        }
        point(&out, w, 16, 16)
    };
    let (x, z) = ([40.0, 0.0, 0.0], [0.0, 0.0, 40.0]);
    let corner = [-20.0, 0.0, -20.0];
    let flat = lit(square(corner, z, x, [0.0, 1.0, 0.0], 0));
    let ridge = lit(square(corner, z, x, [-0.97, 0.24, 0.0], 0));
    // The far side of a wall that stands back to back with another.
    let behind = lit(square(corner, x, z, [0.0, -1.0, 0.0], 0));
    eprintln!("flat {flat:?}, ridge {ridge:?}, behind {behind:?}");
    assert!(flat[1] > 0.45 && ridge[1] > 0.45 && behind[1] > 0.45);
    assert!(flat[3] > 0.99 && ridge[3] > 0.99 && behind[3] > 0.99);
}
