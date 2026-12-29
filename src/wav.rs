//! WAV files as mono 16 kHz float.

pub fn read(b: &[u8]) -> Result<Vec<f32>, String> {
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut at, mut fmt) = (12, None);
    while at + 8 <= b.len() {
        let (id, body) = (&b[at..at + 4], at + 8);
        // a WAV written to a pipe has no real size: take what is there
        let end = body.saturating_add(u32_at(at + 4) as usize).min(b.len());
        if id == b"fmt " && end - body >= 16 {
            let mut kind = u16_at(body);
            if kind == 0xfffe && end - body >= 26 {
                kind = u16_at(body + 24); // WAVE_FORMAT_EXTENSIBLE
            }
            fmt = Some((kind, u16_at(body + 2) as usize, u32_at(body + 4), u16_at(body + 14)));
        } else if id == b"data" {
            let (kind, channels, rate, bits) = fmt.ok_or("no format in the WAV file")?;
            let width = bits as usize / 8;
            let sample: fn(&[u8]) -> f32 = match (kind, bits) {
                (1, 16) => |s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
                (1, 24) => |s| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8388608.0,
                (1, 32) => |s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2147483648.0,
                (3, 32) => |s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                _ => return Err(format!("unknown WAV format: {kind}, {bits} bits")),
            };
            if channels == 0 || !tinyasr::lid::RATES.contains(&rate) {
                return Err("broken WAV header".into());
            }
            let mono: Vec<f32> = b[body..end]
                .chunks_exact(width * channels)
                .map(|f| f.chunks_exact(width).map(sample).sum::<f32>() / channels as f32)
                .collect();
            return Ok(if rate == 16_000 { mono } else { tinyasr::lid::resample(&mono, rate, 16_000) });
        }
        at = end + (end & 1);
    }
    Err("no audio in the WAV file".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(channels: u16, rate: u32, samples: &[i16], size: Option<u32>) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
        b.extend(channels.to_le_bytes());
        b.extend(rate.to_le_bytes());
        b.extend([0; 6]);
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend(size.unwrap_or(samples.len() as u32 * 2).to_le_bytes());
        b.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        b
    }

    #[test]
    fn reads() {
        assert_eq!(read(&wav(1, 16_000, &[0, 16384, -32768], None)).unwrap(), [0.0, 0.5, -1.0]);
        assert_eq!(read(&wav(2, 16_000, &[16384, 0], Some(u32::MAX))).unwrap(), [0.25]);
        let n = read(&wav(1, 48_000, &[0; 4800], None)).unwrap().len();
        assert!((1590..=1610).contains(&n), "{n}");
    }

    #[test]
    fn broken_files_are_errors() {
        let good = wav(1, 16_000, &[1, 2, 3], None);
        for n in 0..44 {
            assert!(read(&good[..n]).is_err(), "{n}");
        }
        assert!(read(&wav(0, 16_000, &[1], None)).is_err() && read(&wav(1, 0, &[1], None)).is_err());
    }
}
