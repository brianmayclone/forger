//! Unpacks BC7 and BC5 for drivers without them. The materials of Forger only use
//! mode 6, one line of sixteen shades per block. Other modes become pink.

const SHARES: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
const BYTES: usize = 16;

/// The two ends of a block in mode 6 and where each point lies between them.
pub fn line(bytes: &[u8]) -> Option<([[u8; 4]; 2], [u8; 16])> {
    let mut bits = u128::from_le_bytes(bytes.try_into().unwrap());
    let mut take = |n: u32| {
        let v = bits as u32 & ((1 << n) - 1);
        bits >>= n;
        v
    };
    if take(7) != 1 << 6 {
        return None;
    }
    let mut ends = [[0u32; 4]; 2];
    for channel in 0..4 {
        for end in &mut ends {
            end[channel] = take(7) << 1;
        }
    }
    for end in &mut ends {
        let low = take(1);
        end.iter_mut().for_each(|v| *v |= low);
    }
    // The highest bit of the first point is always zero and left out.
    let shares = std::array::from_fn(|i| take(if i == 0 { 3 } else { 4 }) as u8);
    Some((ends.map(|e| e.map(|v| v as u8)), shares))
}

fn block(bytes: &[u8]) -> [[u8; 4]; 16] {
    let Some((ends, shares)) = line(bytes) else { return [[255, 0, 255, 255]; 16] };
    let ends = ends.map(|e| e.map(u32::from));
    shares.map(|share| {
        let share = SHARES[share as usize];
        std::array::from_fn(|c| (((64 - share) * ends[0][c] + share * ends[1][c] + 32) >> 6) as u8)
    })
}

/// Half a block of BC5: eight shades between two, or six with black and white.
fn channel(bytes: &[u8]) -> [u8; 16] {
    let bits = u64::from_le_bytes(bytes.try_into().unwrap());
    let (a, b) = (bits as u32 & 255, bits as u32 >> 8 & 255);
    let shades: [u8; 8] = std::array::from_fn(|i| match (i as u32, a > b) {
        (0, _) => a as u8,
        (1, _) => b as u8,
        (i, true) => (((8 - i) * a + (i - 1) * b + 3) / 7) as u8,
        (6, _) => 0,
        (7, _) => 255,
        (i, _) => (((6 - i) * a + (i - 1) * b + 2) / 5) as u8,
    });
    std::array::from_fn(|i| shades[(bits >> (16 + 3 * i) & 7) as usize])
}

/// BC5 with its two channels.
fn slopes(bytes: &[u8]) -> [[u8; 2]; 16] {
    let (x, y) = (channel(&bytes[..8]), channel(&bytes[8..]));
    std::array::from_fn(|i| [x[i], y[i]])
}

/// Layers of `w` by `h` points as RGBA.
pub fn unpack(data: &[u8], w: usize, h: usize) -> Vec<u8> {
    spread(data, w, h, block)
}

/// The same for BC5, as two bytes per point.
pub fn unpack_slopes(data: &[u8], w: usize, h: usize) -> Vec<u8> {
    spread(data, w, h, slopes)
}

fn spread<const N: usize>(data: &[u8], w: usize, h: usize, block: impl Fn(&[u8]) -> [[u8; N]; 16]) -> Vec<u8> {
    let (wide, high) = (w.div_ceil(4), h.div_ceil(4));
    let mut out = Vec::with_capacity(data.len() * N);
    for layer in data.chunks_exact(wide * high * BYTES) {
        let mut picture = vec![0; w * h * N];
        for (i, bytes) in layer.chunks_exact(BYTES).enumerate() {
            let (left, top) = (i % wide * 4, i / wide * 4);
            for (k, point) in block(bytes).iter().enumerate() {
                let (x, y) = (left + k % 4, top + k / 4);
                if x < w && y < h {
                    picture[(y * w + x) * N..][..N].copy_from_slice(point);
                }
            }
        }
        out.extend(picture);
    }
    out
}

/// What packs the materials in anyOS.
#[cfg(test)]
#[path = "../../../anyos/apps/forger/src/textures/blocks.rs"]
#[allow(dead_code)]
mod packer;

#[cfg(test)]
mod tests {
    use super::{packer, unpack, unpack_slopes};

    #[test]
    fn packed_pictures_come_back() {
        let side = 32;
        // Slopes of colour, as smooth as the blocks can hold.
        let picture: Vec<u8> = (0..side * side).flat_map(|i| {
            let k = (i % side + i / side) as u8 * 4;
            [k, k / 2 + 60, 128, 255]
        }).collect();
        let packed = packer::squeeze(&picture, side, packer::bc7);
        let back = unpack(&packed, side, side);
        assert_eq!(back.len(), picture.len());
        let off = picture.iter().zip(&back).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(off <= Some(3), "{off:?}");
    }

    #[test]
    fn packed_slopes_come_back() {
        let side = 32;
        let picture: Vec<u8> = (0..side * side).flat_map(|i| [(i % side) as u8 * 6, 255 - (i / side) as u8 * 5, 0, 255]).collect();
        let packed = packer::squeeze(&picture, side, packer::bc5);
        let back = unpack_slopes(&packed, side, side);
        assert_eq!(back.len(), side * side * 2);
        let off = picture.chunks_exact(4).zip(back.chunks_exact(2)).map(|(a, b)| a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1]))).max();
        assert!(off <= Some(3), "{off:?}");
    }
}
