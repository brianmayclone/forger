//! Unpacks BC7 for drivers without it. The materials of Forger only use
//! mode 6, one line of sixteen shades per block. Other modes become pink.

const SHARES: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
const BYTES: usize = 16;

fn block(bytes: &[u8]) -> [[u8; 4]; 16] {
    let mut bits = u128::from_le_bytes(bytes.try_into().unwrap());
    let mut take = |n: u32| {
        let v = bits as u32 & ((1 << n) - 1);
        bits >>= n;
        v
    };
    if take(7) != 1 << 6 {
        return [[255, 0, 255, 255]; 16];
    }
    let mut ends = [[0; 4]; 2];
    for channel in 0..4 {
        for end in &mut ends {
            end[channel] = take(7) << 1;
        }
    }
    for end in &mut ends {
        let low = take(1);
        end.iter_mut().for_each(|v| *v |= low);
    }
    std::array::from_fn(|i| {
        // The highest bit of the first point is always zero and left out.
        let share = SHARES[take(if i == 0 { 3 } else { 4 }) as usize];
        std::array::from_fn(|c| (((64 - share) * ends[0][c] + share * ends[1][c] + 32) >> 6) as u8)
    })
}

/// Layers of `w` by `h` points as RGBA.
pub fn unpack(data: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (wide, high) = (w.div_ceil(4), h.div_ceil(4));
    let mut out = Vec::with_capacity(data.len() * 4);
    for layer in data.chunks_exact(wide * high * BYTES) {
        let mut picture = vec![0; w * h * 4];
        for (i, bytes) in layer.chunks_exact(BYTES).enumerate() {
            let (left, top) = (i % wide * 4, i / wide * 4);
            for (k, point) in block(bytes).iter().enumerate() {
                let (x, y) = (left + k % 4, top + k / 4);
                if x < w && y < h {
                    picture[(y * w + x) * 4..][..4].copy_from_slice(point);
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
    use super::{packer, unpack};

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
}
