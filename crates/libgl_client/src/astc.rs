//! Turns BC7 into ASTC for phones and tablets, block by block and with the
//! same size. Mode 6 of BC7, the only one that the materials of Forger use, and
//! ASTC with one line of colours are nearly the same thing: two ends and
//! sixteen shades. Only the ends have to be rounded a little.

pub mod probe;

/// Blocks of four by four points.
pub const KIND: u32 = 0x93B0;
const BYTES: usize = 16;
/// Trits of five values together with their code, see the specification of
/// KHR_texture_compression_astc_ldr, "Integer Sequence Encoding".
const fn trits(t: u32) -> [u32; 5] {
    let (c, t3, t4);
    if t >> 2 & 7 == 7 {
        c = (t >> 5) << 2 | t & 3;
        (t3, t4) = (2, 2);
    } else {
        c = t & 31;
        (t3, t4) = if t >> 5 & 3 == 3 { (t >> 7, 2) } else { (t >> 5 & 3, t >> 7) };
    }
    if c & 3 == 3 {
        [(c >> 3 & 1) << 1 | (c >> 2 & 1) & !(c >> 3 & 1), c >> 4, 2, t3, t4]
    } else if c >> 2 & 3 == 3 {
        [c & 3, 2, 2, t3, t4]
    } else {
        [(c >> 1 & 1) << 1 | (c & 1) & !(c >> 1 & 1), c >> 2 & 3, c >> 4, t3, t4]
    }
}

/// How finely the ends are kept: so many bits and a trit for each number.
struct Range {
    bits: u32,
    /// The value of each code, and the code that is nearest to each value.
    values: [u8; 192],
    nearest: [u8; 256],
}

const fn range(bits: u32) -> Range {
    let mut values = [0; 192];
    let mut code = 0;
    while code < 3 << bits {
        // A code has the trit above its bits.
        let (low, trit) = (code & ((1 << bits) - 1), code >> bits);
        let a = if low & 1 == 1 { 0x1FF } else { 0 };
        let high = low >> 1;
        let (b, c) = if bits == 6 { (high << 4 | high >> 4, 5) } else { (high << 6 | high, 22) };
        let t = (trit * c + b) ^ a;
        values[code as usize] = (a & 0x80 | t >> 2) as u8;
        code += 1;
    }
    let mut nearest = [0; 256];
    let mut v = 0;
    while v < 256 {
        let (mut best, mut code) = (0, 1);
        while code < 3 << bits {
            if values[code].abs_diff(v as u8) < values[best].abs_diff(v as u8) {
                best = code;
            }
            code += 1;
        }
        nearest[v] = best as u8;
        v += 1;
    }
    Range { bits, values, nearest }
}

static FINE: Range = range(6);
static ROUGH: Range = range(4);

/// The smallest code of five trits.
static CODES: [u8; 243] = {
    let mut codes = [0; 243];
    let mut t = 256;
    while t > 0 {
        t -= 1;
        let [a, b, c, d, e] = trits(t as u32);
        codes[(a + 3 * (b + 3 * (c + 3 * (d + 3 * e)))) as usize] = t as u8;
    }
    codes
};

struct Bits {
    all: u128,
    at: u32,
}

impl Bits {
    fn put(&mut self, value: u32, count: u32) {
        self.all |= (value as u128 & ((1 << count) - 1)) << self.at;
        self.at += count;
    }
}

/// Numbers with a trit each, five at a time share eight bits.
fn sequence(out: &mut Bits, codes: &[u8], bits: u32) {
    const PARTS: [(u32, u32); 5] = [(0, 2), (2, 2), (4, 1), (5, 2), (7, 1)];
    for five in codes.chunks(5) {
        let all = five.iter().rev().fold(0, |sum, c| sum * 3 + (*c as usize >> bits));
        let code = CODES[all] as u32;
        for (c, (from, count)) in five.iter().zip(PARTS) {
            out.put(*c as u32, bits);
            out.put(code >> from, count);
        }
    }
}

/// Eight steps instead of sixteen leave more room for the ends.
fn coarser(share: u8) -> u8 {
    (share * 7 + 7) / 15
}

/// Writes a block. `deep` has all sixteen shades.
fn write(ends: [[u8; 4]; 2], mut shares: [u8; 16], solid: bool, deep: bool) -> [u8; BYTES] {
    let range = if solid || !deep { &FINE } else { &ROUGH };
    let channels = if solid { 3 } else { 4 };
    let mut codes = ends.map(|e| e.map(|v| range.nearest[v as usize]));
    let sum = |e: &[u8; 4]| e[..3].iter().map(|c| range.values[*c as usize] as u32).sum::<u32>();
    // The brighter end comes last, otherwise it would mean something else.
    if sum(&codes[1]) < sum(&codes[0]) {
        codes.swap(0, 1);
        shares = shares.map(|s| 15 - s);
    }
    let mut out = Bits { all: 0, at: 0 };
    out.put(if deep { 0x242 } else { 0x053 }, 11);
    out.put(0, 2);
    out.put(if solid { 8 } else { 12 }, 4);
    let mut line = [0; 8];
    for c in 0..channels {
        (line[2 * c], line[2 * c + 1]) = (codes[0][c], codes[1][c]);
    }
    sequence(&mut out, &line[..2 * channels], range.bits);
    // The shades stand at the other end and the wrong way round.
    let mut shades = Bits { all: 0, at: 0 };
    for s in shares {
        if deep { shades.put(s as u32, 4) } else { shades.put(coarser(s) as u32, 3) }
    }
    (out.all | shades.all.reverse_bits()).to_le_bytes()
}

/// How far the colours are off with these ends, and with shades so wide apart.
fn off(ends: &[[u8; 4]; 2], range: &Range, steps: u32) -> u32 {
    (0..4).map(|c| {
        let round = |v: u8| range.values[range.nearest[v as usize] as usize].abs_diff(v) as u32;
        round(ends[0][c]).max(round(ends[1][c])) * steps * 2 + ends[0][c].abs_diff(ends[1][c]) as u32 * (steps == 7) as u32
    }).max().unwrap_or(0) * if steps == 7 { 15 } else { 7 }
}

pub fn from_bc7(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for bytes in data.chunks_exact(BYTES) {
        let (ends, shares) = super::blocks::line(bytes).unwrap_or(([[255, 0, 255, 255]; 2], [0; 16]));
        let solid = ends[0][3] == 255 && ends[1][3] == 255;
        let deep = solid || off(&ends, &ROUGH, 15) <= off(&ends, &FINE, 7);
        out.extend(write(ends, shares, solid, deep));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_are_those_of_the_specification() {
        assert_eq!((FINE.values[0], FINE.values[1], FINE.values[64], FINE.values[191]), (0, 255, 1, 129));
        assert_eq!((ROUGH.values[0], ROUGH.values[1], ROUGH.values[16]), (0, 255, 5));
        let most = |r: &Range| (0..=255u8).map(|v| r.values[r.nearest[v as usize] as usize].abs_diff(v)).max();
        assert_eq!((most(&FINE), most(&ROUGH)), (Some(1), Some(3)));
        for (i, code) in CODES.iter().enumerate() {
            let [a, b, c, d, e] = trits(*code as u32);
            assert_eq!(a + 3 * (b + 3 * (c + 3 * (d + 3 * e))), i as u32);
        }
    }

    /// Writes blocks for a look with another decoder, such as texture2ddecoder for Python.
    #[test]
    #[ignore]
    fn blocks_for_others() {
        let file = std::env::var("FORGER_BLOCKS").unwrap();
        let data = std::fs::read(&file).unwrap();
        std::fs::write(format!("{file}.astc"), from_bc7(&data)).unwrap();
        std::fs::write(format!("{file}.rgba"), crate::blocks::unpack(&data, 256, data.len() / 1024 * 4)).unwrap();
    }
}
