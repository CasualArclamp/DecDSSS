// made by CasualArclamp
//! Audio from an I/Q recording of an AM or sideband signal, one sideband at a time.
//!
//! An AM transmitter sends the same audio on both sidebands. On HF each sideband
//! fades by itself (selective fading), so a block that is lost on one sideband can
//! be good on the other. A receiver that has the I/Q samples can thus decode the
//! signal several times, each time from a different *branch*, and keep every frame
//! that any branch decodes. The branches are:
//!
//! - the upper sideband alone,
//! - the lower sideband alone,
//! - both sidebands, turned by the carrier's phase (synchronous AM),
//! - the envelope, as a diode detector gives it.
//!
//! All of this works on a whole recording at a time (the carrier filter runs
//! forward and then backward), so it is for files, not for a live stream.

use crate::Iq;
use crate::fir::Fir;
use crate::resample::bessel_i0;
use std::f64::consts::PI;

/// One way to get audio out of the I/Q samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    Upper,
    Lower,
    /// Both sidebands against the recovered carrier. Needs a carrier.
    Sync,
    /// The magnitude of the samples. Needs a carrier.
    Envelope,
}

impl Branch {
    pub const ALL: [Branch; 4] = [Branch::Upper, Branch::Lower, Branch::Sync, Branch::Envelope];

    pub fn label(self) -> &'static str {
        match self {
            Branch::Upper => "usb",
            Branch::Lower => "lsb",
            Branch::Sync => "sync",
            Branch::Envelope => "env",
        }
    }

    /// Sync and Envelope are only audio when a carrier is there.
    pub fn needs_carrier(self) -> bool {
        matches!(self, Branch::Sync | Branch::Envelope)
    }
}

/// Lowest audio frequency a sideband branch keeps, Hz. The carrier is 100 Hz below
/// it, outside the filter.
const AUDIO_LOW_HZ: f64 = 100.0;
/// Highest audio frequency a sideband branch keeps, Hz (or 0.45 of the sample rate,
/// if that is lower). The 4 kHz profile ends at 4300 Hz, and a receiver searches
/// 100 Hz more.
const AUDIO_HIGH_HZ: f64 = 4500.0;
/// Width of the sideband filter's edges, Hz.
const EDGE_HZ: f64 = 100.0;
/// Corner of the carrier filter, Hz: wide enough for HF fading (a few hertz),
/// narrow enough to keep the audio (from 100 Hz) out.
const CARRIER_HZ: f64 = 10.0;
/// How far from 0 Hz the carrier is looked for, Hz.
const CARRIER_SEARCH_HZ: f64 = 150.0;
/// The carrier's line must be this far above the median of the search, as a power
/// ratio (20 dB).
const CARRIER_RATIO: f64 = 100.0;
/// RMS level of the audio given out.
const OUT_RMS: f32 = 0.1;

/// A Kaiser-windowed low-pass, 60 dB down, with unity gain at 0 Hz.
fn lowpass(rate: f64, cutoff_hz: f64, edge_hz: f64) -> Vec<f32> {
    let beta = 0.1102 * (60.0 - 8.7);
    let width = 2.0 * PI * edge_hz / rate;
    let n = (((60.0 - 8.0) / (2.285 * width)).ceil() as usize) | 1; // odd
    let mid = (n / 2) as f64;
    let fc = cutoff_hz / rate;
    let mut taps: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 - mid;
            let sinc = if t == 0.0 {
                2.0 * fc
            } else {
                (2.0 * PI * fc * t).sin() / (PI * t)
            };
            let r = t / mid;
            sinc * bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta)
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t /= sum);
    taps.into_iter().map(|t| t as f32).collect()
}

/// Where the carrier is, in hertz from the centre of the recording, if there is
/// one within ±150 Hz. Looks at the first eight seconds.
pub fn find_carrier(iq: &[Iq], rate: f64) -> Option<f64> {
    // Block means bring the rate down to about 1 kHz. That is a poor filter, but
    // the carrier is the strongest thing in the recording by far.
    let m = (rate / 1000.0).round().max(1.0) as usize;
    let low_rate = rate / m as f64;
    let low: Vec<Iq> = iq
        .chunks_exact(m)
        .take((8.0 * low_rate) as usize)
        .map(|c| c.iter().sum::<Iq>() / m as f32)
        .collect();
    if low.len() < low_rate as usize {
        return None;
    }
    // A plain Fourier sum on a grid a fifth of the resolution apart.
    let step = 0.2 * low_rate / low.len() as f64;
    let bins = (CARRIER_SEARCH_HZ / step) as i64;
    let power: Vec<f64> = (-bins..=bins)
        .map(|k| {
            let w = -2.0 * PI * k as f64 * step / low_rate;
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (n, v) in low.iter().enumerate() {
                let (s, c) = (w * n as f64).sin_cos();
                re += f64::from(v.re) * c - f64::from(v.im) * s;
                im += f64::from(v.re) * s + f64::from(v.im) * c;
            }
            re * re + im * im
        })
        .collect();
    let (best, &peak) = power.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    let mut sorted = power.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    (peak > CARRIER_RATIO * median).then(|| (best as i64 - bins) as f64 * step)
}

/// The samples moved down by `hz`.
fn shifted(iq: &[Iq], rate: f64, hz: f64) -> Vec<Iq> {
    let w = -2.0 * PI * hz / rate;
    iq.iter()
        .enumerate()
        .map(|(n, &v)| {
            let (s, c) = (w * n as f64).sin_cos();
            v * Iq::new(c as f32, s as f32)
        })
        .collect()
}

/// The carrier alone: two one-pole low-passes forward, then the same two backward,
/// so the result has no delay and no phase shift.
fn carrier_of(x: &[Iq], rate: f64) -> Vec<Iq> {
    let a = (1.0 - (-2.0 * PI * CARRIER_HZ / rate).exp()) as f32;
    let mut y = x.to_vec();
    for _ in 0..2 {
        let mut s = y.first().copied().unwrap_or_default();
        for v in y.iter_mut() {
            s += (*v - s) * a;
            *v = s;
        }
    }
    for _ in 0..2 {
        let mut s = y.last().copied().unwrap_or_default();
        for v in y.iter_mut().rev() {
            s += (*v - s) * a;
            *v = s;
        }
    }
    y
}

/// One sideband as audio: the band from 100 Hz to 4 kHz above the carrier.
fn sideband(x: &[Iq], rate: f64) -> Vec<f32> {
    let high = AUDIO_HIGH_HZ.min(0.45 * rate);
    let centre = 0.5 * (AUDIO_LOW_HZ + high);
    let mut fir = Fir::new(lowpass(rate, 0.5 * (high - AUDIO_LOW_HZ), EDGE_HZ));
    let delay = fir.delay();
    let w = 2.0 * PI * centre / rate;
    // Down by the band's centre, low-pass, up again, real part. The filter's delay
    // is taken off so every branch has the same timing.
    shifted(x, rate, centre)
        .iter()
        .chain(std::iter::repeat_n(&Iq::default(), delay))
        .map(|&v| fir.push(v))
        .skip(delay)
        .enumerate()
        .map(|(n, v)| {
            let (s, c) = (w * n as f64).sin_cos();
            v.re * c as f32 - v.im * s as f32
        })
        .collect()
}

/// The audio of one branch, at the recording's own sample rate, as long as the
/// recording. `carrier_hz` is from [`find_carrier`]; without a carrier (`None`) the
/// sideband branches take the centre of the recording as the carrier's place, and
/// the other two give `None`.
pub fn demodulate(
    iq: &[Iq],
    rate: f64,
    carrier_hz: Option<f64>,
    branch: Branch,
) -> Option<Vec<f32>> {
    if branch.needs_carrier() && carrier_hz.is_none() {
        return None;
    }
    let x = shifted(iq, rate, carrier_hz.unwrap_or(0.0));
    let mut audio: Vec<f32> = match branch {
        Branch::Upper => sideband(&x, rate),
        Branch::Lower => {
            let mirrored: Vec<Iq> = x.iter().map(|v| v.conj()).collect();
            sideband(&mirrored, rate)
        }
        Branch::Sync => {
            let c = carrier_of(&x, rate);
            // Turned by the carrier's phase; less the carrier itself, the level |c|.
            x.iter()
                .zip(&c)
                .map(|(v, c)| (v * c.conj()).re / c.norm().max(1e-12) - c.norm())
                .collect()
        }
        Branch::Envelope => {
            let c = carrier_of(&x, rate);
            x.iter().zip(&c).map(|(v, c)| v.norm() - c.norm()).collect()
        }
    };
    let power =
        audio.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / audio.len().max(1) as f64;
    let gain = OUT_RMS / (power.sqrt() as f32).max(1e-12);
    audio.iter_mut().for_each(|v| *v *= gain);
    Some(audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 12_000.0;

    /// An AM signal: a carrier `offset` Hz off, with a tone `up` Hz above it at
    /// amplitude `a_up` and a tone `down` Hz below it at `a_down`.
    fn am(offset: f64, up: f64, a_up: f32, down: f64, a_down: f32) -> Vec<Iq> {
        let tone = |hz: f64, n: usize| {
            let (s, c) = (2.0 * PI * hz * n as f64 / RATE).sin_cos();
            Iq::new(c as f32, s as f32)
        };
        (0..(4.0 * RATE) as usize)
            .map(|n| {
                tone(offset, n) + tone(offset + up, n) * a_up + tone(offset - down, n) * a_down
            })
            .collect()
    }

    /// The amplitude of `hz` in `x`, from the middle of it.
    fn level(x: &[f32], hz: f64) -> f64 {
        let mid = &x[x.len() / 4..3 * x.len() / 4];
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &v) in mid.iter().enumerate() {
            let (s, c) = (2.0 * PI * hz * n as f64 / RATE).sin_cos();
            re += f64::from(v) * c;
            im += f64::from(v) * s;
        }
        2.0 * (re * re + im * im).sqrt() / mid.len() as f64
    }

    #[test]
    fn the_carrier_is_found_where_it_is() {
        for offset in [-73.4, 0.0, 12.25] {
            let found = find_carrier(&am(offset, 1000.0, 0.1, 1700.0, 0.1), RATE).expect("carrier");
            assert!((found - offset).abs() < 0.1, "{found} for {offset}");
        }
    }

    #[test]
    fn no_carrier_in_a_sideband_recording() {
        // Two tones of equal level and nothing near 0 Hz.
        let iq: Vec<Iq> = am(0.0, 1000.0, 1.0, 1700.0, 1.0)
            .iter()
            .map(|v| v - Iq::new(1.0, 0.0))
            .collect();
        assert_eq!(find_carrier(&iq, RATE), None);
        assert!(demodulate(&iq, RATE, None, Branch::Sync).is_none());
        assert!(demodulate(&iq, RATE, None, Branch::Upper).is_some());
    }

    #[test]
    fn each_sideband_branch_hears_its_own_side_only() {
        let iq = am(5.0, 1000.0, 0.1, 1700.0, 0.1);
        let carrier = find_carrier(&iq, RATE);
        let upper = demodulate(&iq, RATE, carrier, Branch::Upper).unwrap();
        let lower = demodulate(&iq, RATE, carrier, Branch::Lower).unwrap();
        assert_eq!(upper.len(), iq.len());
        // 60 dB filters: the other side's tone is at least 50 dB down.
        assert!(level(&upper, 1700.0) < 0.003 * level(&upper, 1000.0));
        assert!(level(&lower, 1000.0) < 0.003 * level(&lower, 1700.0));
    }

    #[test]
    fn the_carrier_branches_hear_both_sides() {
        let iq = am(-20.0, 1000.0, 0.1, 1700.0, 0.05);
        let carrier = find_carrier(&iq, RATE);
        for branch in [Branch::Sync, Branch::Envelope] {
            let audio = demodulate(&iq, RATE, carrier, branch).unwrap();
            let ratio = level(&audio, 1000.0) / level(&audio, 1700.0);
            assert!((ratio - 2.0).abs() < 0.1, "{branch:?}: {ratio}");
        }
    }
}
