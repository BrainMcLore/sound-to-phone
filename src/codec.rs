//! Packets for the phone. Every packet is 10 ms and can be decoded on its own.

pub const FRAMES: usize = 480;
pub const PCM: u8 = 0;
pub const ADPCM: u8 = 1;
/// Nothing is playing on the PC.
pub const IDLE: u8 = 2;

/// Type byte, a zero for alignment, then interleaved 16-bit samples.
pub fn pcm(samples: &[i16]) -> Vec<u8> {
    let mut out = vec![PCM, 0];
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
const STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
    118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
    6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

#[derive(Clone, Copy, Default)]
struct Channel {
    value: i32,
    index: i32,
}

impl Channel {
    fn apply(&mut self, code: u8) {
        let step = STEP[self.index as usize];
        let mut diff = step >> 3;
        for (bit, shift) in [(4, 0), (2, 1), (1, 2)] {
            if code & bit != 0 {
                diff += step >> shift;
            }
        }
        self.value = (self.value + if code & 8 != 0 { -diff } else { diff }).clamp(-32768, 32767);
        self.index = (self.index + INDEX[(code & 7) as usize]).clamp(0, 88);
    }

    fn encode(&mut self, sample: i16) -> u8 {
        let step = STEP[self.index as usize];
        let diff = sample as i32 - self.value;
        let code = ((diff.abs() * 4 / step).min(7)) as u8 | if diff < 0 { 8 } else { 0 };
        self.apply(code);
        code
    }
}

/// IMA ADPCM, four times smaller than PCM: Bluetooth networks are slow.
#[derive(Default)]
pub struct Encoder([Channel; 2]);

impl Encoder {
    /// Type byte, a zero, then value and index of both channels, then one byte per frame.
    pub fn encode(&mut self, samples: &[i16]) -> Vec<u8> {
        let mut out = vec![ADPCM, 0];
        for c in &self.0 {
            out.extend((c.value as i16).to_le_bytes());
            out.extend((c.index as i16).to_le_bytes());
        }
        out.extend(samples.as_chunks::<2>().0.iter().map(|f| self.0[0].encode(f[0]) | self.0[1].encode(f[1]) << 4));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(packet: &[u8]) -> Vec<i16> {
        let word = |i: usize| i16::from_le_bytes([packet[i], packet[i + 1]]) as i32;
        let mut c = [Channel { value: word(2), index: word(4) }, Channel { value: word(6), index: word(8) }];
        let mut out = Vec::new();
        for b in &packet[10..] {
            c[0].apply(b & 15);
            c[1].apply(b >> 4);
            out.extend([c[0].value as i16, c[1].value as i16]);
        }
        out
    }

    #[test]
    fn adpcm_is_small_and_close_to_the_original() {
        let wave = |i: usize, hz: f32| ((i as f32 * hz * std::f32::consts::TAU / 48_000.0).sin() * 12_000.0) as i16;
        let samples: Vec<i16> = (0..FRAMES * 20).flat_map(|i| [wave(i, 440.0), wave(i, 1_000.0)]).collect();
        let mut encoder = Encoder::default();
        let packets: Vec<_> = samples.chunks(FRAMES * 2).map(|c| encoder.encode(c)).collect();
        assert_eq!((packets[0].len(), pcm(&samples[..FRAMES * 2]).len()), (490, 1922));
        // The last packets are decoded without the ones before.
        let got: Vec<i16> = packets[10..].iter().flat_map(|p| decode(p)).collect();
        let want = &samples[FRAMES * 20..];
        let power = |i: &mut dyn Iterator<Item = f64>| i.map(|x| x * x).sum::<f64>();
        let noise = power(&mut got.iter().zip(want).map(|(a, b)| *a as f64 - *b as f64));
        let snr = 10.0 * (power(&mut want.iter().map(|x| *x as f64)) / noise).log10();
        assert!(snr > 30.0, "{snr}");
    }

    #[test]
    fn extremes_do_not_overflow() {
        let samples: Vec<i16> = (0..FRAMES * 2).map(|i| if i % 4 < 2 { i16::MIN } else { i16::MAX }).collect();
        assert_eq!(decode(&Encoder::default().encode(&samples)).len(), FRAMES * 2);
    }
}
