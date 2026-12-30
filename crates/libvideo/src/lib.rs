//! Stands in for the media library of anyOS with the little Forger uses of
//! it: Ogg Vorbis at 48 kHz, read from memory.

use std::io::Cursor;
use std::sync::Arc;

use lewton::inside_ogg::OggStreamReader;

pub struct AudioDecoder {
    stream: OggStreamReader<Cursor<Vec<u8>>>,
    channels: usize,
    /// Decoded, but there was no room for it yet. Both sides in turn.
    waiting: Vec<i16>,
    frames: u64,
}

impl AudioDecoder {
    pub fn from_bytes(data: Arc<Vec<u8>>) -> Option<Self> {
        let data = Arc::try_unwrap(data).unwrap_or_else(|shared| shared.to_vec());
        let stream = OggStreamReader::new(Cursor::new(data)).ok()?;
        let channels = stream.ident_hdr.audio_channels as usize;
        (stream.ident_hdr.audio_sample_rate == 48_000 && matches!(channels, 1 | 2)).then_some(Self { stream, channels, waiting: Vec::new(), frames: 0 })
    }

    /// Frames of two samples and the time of the first in milliseconds, None
    /// at the end.
    pub fn next_pcm(&mut self, pcm: &mut [i16]) -> Result<Option<(usize, u64)>, ()> {
        while self.waiting.is_empty() {
            let Some(packet) = self.stream.read_dec_packet_itl().map_err(|_| ())? else { return Ok(None) };
            if self.channels == 2 {
                self.waiting = packet;
            } else {
                self.waiting.extend(packet.iter().flat_map(|s| [*s; 2]));
            }
        }
        let count = self.waiting.len().min(pcm.len()) / 2 * 2;
        if count == 0 {
            return Err(());
        }
        pcm[..count].copy_from_slice(&self.waiting[..count]);
        self.waiting.drain(..count);
        let time = self.frames / 48;
        self.frames += count as u64 / 2;
        Ok(Some((count / 2, time)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_no_recording_is_refused() {
        for data in [&b""[..], b"OggS", &[0; 4096]] {
            assert!(AudioDecoder::from_bytes(Arc::new(data.to_vec())).is_none());
        }
    }

    /// Every recording that came with the game, where there are any.
    #[test]
    fn recordings_decode_to_the_end() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        for set in ["voices/en", "voices/de", "voices/fr", "voices/it", "music"] {
            let path = folder.join(set);
            if !path.exists() {
                continue;
            }
            let mut songs = 0;
            for file in std::fs::read_dir(path).unwrap() {
                let file = file.unwrap();
                if file.path().extension().is_none_or(|x| x != "ogg") {
                    continue;
                }
                let data = std::fs::read(file.path()).unwrap();
                let page = data.windows(4).rposition(|w| w == b"OggS").unwrap();
                let long = u64::from_le_bytes(data[page + 6..page + 14].try_into().unwrap());
                let mut decoder = AudioDecoder::from_bytes(Arc::new(data)).expect("opens");
                if set == "music" {
                    assert_eq!(decoder.channels, 2);
                    songs += 1;
                }
                let (mut pcm, mut frames, mut loudest) = ([0; 1000], 0, 0);
                while let Some((count, _)) = decoder.next_pcm(&mut pcm).expect("decodes") {
                    frames += count as u64;
                    loudest = loudest.max(pcm[..count * 2].iter().map(|s| s.unsigned_abs()).max().unwrap());
                }
                assert!(frames.abs_diff(long) < 4800, "{:?}: {frames} of {long}", file.path());
                assert!(loudest > 3000, "{:?} is silent", file.path());
            }
            if set == "music" {
                assert_eq!(songs, 12);
            }
        }
    }
}
