//! Saves a picture of the window as PNG, without compression.

use std::path::Path;

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |sum, &b| (0..8).fold(sum ^ b as u32, |s, _| s >> 1 ^ (s & 1).wrapping_neg() & 0xEDB8_8320))
}

fn part(out: &mut Vec<u8>, name: &[u8; 4], content: &[u8]) {
    out.extend((content.len() as u32).to_be_bytes());
    let begin = out.len();
    out.extend(name);
    out.extend(content);
    out.extend(crc(&out[begin..]).to_be_bytes());
}

/// `pixels` are ARGB, the top row comes first.
pub fn save(path: &Path, width: u32, pixels: &[u32]) -> std::io::Result<()> {
    let mut rows = Vec::with_capacity(pixels.len() * 3 + pixels.len() / width as usize);
    for row in pixels.chunks_exact(width as usize) {
        rows.push(0);
        row.iter().for_each(|p| rows.extend(&p.to_be_bytes()[1..]));
    }
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), &v| ((a + v as u32) % 65521, (a + v as u32 + b) % 65521));
    let mut packed = vec![0x78, 0x01];
    let blocks = rows.chunks(65535);
    let last = blocks.len() - 1;
    for (i, block) in blocks.enumerate() {
        packed.push((i == last) as u8);
        packed.extend((block.len() as u16).to_le_bytes());
        packed.extend((!(block.len() as u16)).to_le_bytes());
        packed.extend(block);
    }
    packed.extend((b << 16 | a).to_be_bytes());
    let mut head = Vec::from(width.to_be_bytes());
    head.extend((pixels.len() as u32 / width).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    part(&mut out, b"IHDR", &head);
    part(&mut out, b"IDAT", &packed);
    part(&mut out, b"IEND", &[]);
    std::fs::write(path, out)
}
