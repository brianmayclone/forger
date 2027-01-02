//! Text in Inter, the font of anyOS, measured as its font library does it.

use std::cell::RefCell;
use std::collections::HashMap;

use ab_glyph::{point, Font, FontVec, GlyphId, ScaleFont};

struct Dots {
    left: i32,
    top: i32,
    wide: usize,
    cover: Vec<u8>,
}

struct Face {
    font: FontVec,
    /// By glyph, size and quarter of a point.
    drawn: HashMap<(GlyphId, u16, u8), Dots>,
}

impl Face {
    fn load(name: &str) -> Option<Self> {
        let path = forger_platform::paths::data().join("fonts").join(name);
        let font = forger_platform::files::read(&path).ok().and_then(|bytes| FontVec::try_from_vec(bytes).ok());
        if font.is_none() {
            forger_platform::say!("the font {} is missing", path.display());
        }
        Some(Self { font: font?, drawn: HashMap::new() })
    }

    /// ab_glyph counts in line heights, anyOS in the size of the em.
    fn scale(&self, size: u16) -> f32 {
        size as f32 * self.font.height_unscaled() / self.font.units_per_em().unwrap_or(1000.0)
    }

    /// Calls for each glyph with its place, gives the width.
    fn walk(&self, size: u16, text: &str, mut each: impl FnMut(GlyphId, f32)) -> f32 {
        let font = self.font.as_scaled(self.scale(size));
        let (mut pen, mut last) = (0.0, None);
        for c in text.chars() {
            let glyph = font.glyph_id(c);
            pen += last.map_or(0.0, |l| font.kern(l, glyph));
            each(glyph, pen);
            pen += font.h_advance(glyph);
            last = Some(glyph);
        }
        pen
    }

    fn dots(&mut self, glyph: GlyphId, size: u16, quarter: u8) -> &Dots {
        let scale = self.scale(size);
        let font = &self.font;
        self.drawn.entry((glyph, size, quarter)).or_insert_with(|| {
            let placed = glyph.with_scale_and_position(scale, point(quarter as f32 * 0.25, 0.0));
            let Some(outline) = font.outline_glyph(placed) else { return Dots { left: 0, top: 0, wide: 1, cover: Vec::new() } };
            let area = outline.px_bounds();
            let wide = area.width() as usize;
            let mut cover = vec![0; wide * area.height() as usize];
            outline.draw(|x, y, c| {
                if let Some(at) = cover.get_mut(y as usize * wide + x as usize) {
                    *at = (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            });
            Dots { left: area.min.x as i32, top: area.min.y as i32, wide: wide.max(1), cover }
        })
    }
}

thread_local! {
    static FACES: RefCell<Option<[Option<Face>; 3]>> = const { RefCell::new(None) };
}

/// 1 is bold, 7 is for books, everything else regular.
fn with<T>(font: u32, work: impl FnOnce(&mut Face) -> T) -> Option<T> {
    FACES.with(|f| {
        let mut faces = f.borrow_mut();
        let faces = faces.get_or_insert_with(|| ["inter-regular.ttf", "inter-bold.ttf", "eb-garamond.ttf"].map(Face::load));
        let face = match font {
            1 => 1,
            7 if faces[2].is_some() => 2,
            _ => 0,
        };
        faces[face].as_mut().map(work)
    })
}

pub fn measure_text(text: &str, font: u16, size: u16) -> (u32, u32) {
    let measured = with(font as u32, |face| {
        let wide = face.walk(size, text, |_, _| {});
        (wide.round() as u32, face.font.as_scaled(face.scale(size)).height().round() as u32)
    });
    measured.unwrap_or((text.chars().count() as u32 * size as u32 / 2, size as u32))
}

fn blend(old: u32, color: u32, a: u32) -> u32 {
    let part = |s: u32| ((color >> s & 255) * a + (old >> s & 255) * (255 - a) + 127) / 255 << s;
    // On see-through ground the text brings its own cover.
    let cover = a + (old >> 24) * (255 - a) / 255;
    cover << 24 | part(16) | part(8) | part(0)
}

/// `at` is the upper left corner of the line.
pub fn draw(to: &mut [u32], width: i32, at: [i32; 2], color: u32, font: u32, size: u16, text: &str) {
    if width <= 0 {
        return;
    }
    let height = to.len() as i32 / width;
    with(font, |face| {
        let base = at[1] + face.font.as_scaled(face.scale(size)).ascent().round() as i32;
        let mut line = Vec::with_capacity(text.len());
        face.walk(size, text, |glyph, pen| line.push((glyph, pen)));
        for (glyph, pen) in line {
            let quarters = (pen * 4.0).round() as i32;
            let dots = face.dots(glyph, size, (quarters & 3) as u8);
            let (left, top) = (at[0] + (quarters >> 2) + dots.left, base + dots.top);
            for (i, &cover) in dots.cover.iter().enumerate().filter(|(_, c)| **c > 0) {
                let (x, y) = (left + (i % dots.wide) as i32, top + (i / dots.wide) as i32);
                if x >= 0 && y >= 0 && x < width && y < height {
                    let old = &mut to[(y * width + x) as usize];
                    *old = blend(*old, color, cover as u32 * (color >> 24) / 255);
                }
            }
        }
    });
}
