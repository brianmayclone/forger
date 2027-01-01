//! What lies over the picture mostly stays as it is, and bringing it to the
//! graphics card takes long. Only the parts that change go there.

/// Equal parts of the height, from top to bottom.
pub const BANDS: u32 = 32;

pub type Sums = [u64; BANDS as usize];

/// A number for the points that is another one if a point changes.
fn sum(pixels: &[u32]) -> u64 {
    const LANES: usize = 16;
    let mut lanes = [0x811C_9DC5_u32; LANES];
    let mut parts = pixels.chunks_exact(LANES);
    for part in &mut parts {
        for i in 0..LANES {
            lanes[i] = (lanes[i] ^ part[i]).wrapping_mul(0x0100_0193);
        }
    }
    let rest = parts.remainder().iter().chain(&lanes);
    rest.fold(0xCBF2_9CE4_8422_2325, |all, n| (all ^ *n as u64).wrapping_mul(0x0100_0000_01B3))
}

/// A bit for each band that differs from the time before.
pub fn changes(before: &mut Sums, pixels: &[u32], width: u32, height: u32) -> u32 {
    let bands = pixels.chunks(width as usize * height.div_ceil(BANDS) as usize);
    bands.zip(before).enumerate().fold(0, |out, (i, (band, old))| {
        let new = sum(band);
        out | ((std::mem::replace(old, new) != new) as u32) << i
    })
}

/// First row and number of rows for each group of bands that has changed.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub fn rows(changed: u32, height: u32) -> impl Iterator<Item = (u32, u32)> {
    let high = height.div_ceil(BANDS);
    let on = move |i: u32| i < BANDS && changed >> i & 1 == 1 && i * high < height;
    (0..BANDS).filter(move |&i| on(i) && (i == 0 || !on(i - 1))).map(move |i| {
        let end = (i..).find(|&k| !on(k)).unwrap_or(BANDS);
        (i * high, (end * high).min(height) - i * high)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changes_is_sent() {
        let (w, h) = (40, 100);
        let (mut before, mut pixels) = ([0; BANDS as usize], vec![0u32; w * h]);
        let all: u32 = rows(changes(&mut before, &pixels, w as u32, h as u32), h as u32).map(|r| r.1).sum();
        assert_eq!(all, 100);
        assert_eq!(changes(&mut before, &pixels, w as u32, h as u32), 0);
        pixels[57 * w + 3] = 1;
        let found: Vec<_> = rows(changes(&mut before, &pixels, w as u32, h as u32), h as u32).collect();
        assert!(matches!(found[..], [(first, n)] if (first..first + n).contains(&57) && n == 4), "{found:?}");
        pixels[99 * w + 39] = 7;
        pixels[0] = 7;
        assert_eq!(rows(changes(&mut before, &pixels, w as u32, h as u32), h as u32).collect::<Vec<_>>(), [(0, 4), (96, 4)]);
    }

    #[test]
    fn rows_cover_every_height_once() {
        for height in 1..400 {
            assert_eq!(rows(u32::MAX, height).collect::<Vec<_>>(), [(0, height)]);
            let (even, odd) = (0x5555_5555, 0xAAAA_AAAA);
            let all: u32 = rows(even, height).chain(rows(odd, height)).map(|r| r.1).sum();
            assert_eq!(all, height);
        }
    }
}
