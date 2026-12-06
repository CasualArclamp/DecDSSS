// made by CasualArclamp
//! The signal-to-noise ratio of the channel, from a block whose chips are known.
//!
//! A decoded block gives the chips that were sent. The received samples are then
//! the sent chips through an unknown channel, plus noise. A least-squares fit of
//! a short channel to the samples takes out all the paths, the echoes included.
//! What the fit leaves is the noise. This is the Es/N0 a receiver gets that
//! collects every path and has no interference between symbols (the matched
//! filter bound).
//!
//! The pilot figure of `payload.rs` is the ratio after the rake. On a channel
//! with echoes a chip or more apart, the echoes of the other symbols count as
//! noise there, and at a low spreading factor that figure is far below the
//! channel's (measured: 2.6 dB read at 27.2 dB, DS2 on the moderate channel).
//!
//! The method:
//! - The samples are taken half a chip apart. The samples on the chip and the
//!   samples between the chips are fitted separately, each as a FIR filter of
//!   the chips. The chips are scrambled, so they are white and the fit is well
//!   conditioned.
//! - The fit is made again for each short window, because the channel changes.
//! - A fit of M taps to W samples of noise alone leaves (W − M)/W of the noise
//!   power (M degrees of freedom go into the taps). The noise figure is the
//!   residual over (W − M).
//! - The signal is the power of the samples less the noise.
//! - A raised-cosine pulse of unit peak, sampled half a chip apart, has
//!   Σ p² = 2·(1 − α/4) (derived: (2/T)·∫p² dt, and ∫p² dt = T·(1 − α/4)). The
//!   signal power of the two sample sets together, over that, is the power of
//!   the one sample at the peak of a single path: the Es/N0 is that times the
//!   spreading factor over the noise.

use decdsss_core::profile::ROLLOFF;
use num_complex::Complex64;

/// How far before the main path the fitted channel starts, seconds.
const SPAN_BEFORE_S: f64 = 2.5e-3;
/// How far after the main path the fitted channel ends, seconds.
const SPAN_AFTER_S: f64 = 4.0e-3;
/// The length of a window, seconds. Measured on two off-air recordings (3 kHz
/// profile, DS2): the fit leaves 20.9 dB at 20 ms, 18.4 dB at 50 ms and 16.7 dB
/// at 100 ms, because the channel moves in a longer window.
const WINDOW_S: f64 = 20e-3;
/// A window has at least this many samples for each tap.
const SAMPLES_A_TAP: usize = 3;

/// Taps before and after the main path for a chip rate.
fn span(chip_rate: f64) -> (usize, usize) {
    (
        ((SPAN_BEFORE_S * chip_rate).ceil() as usize).max(2),
        ((SPAN_AFTER_S * chip_rate).ceil() as usize).max(3),
    )
}

/// Solves the Hermitian system `r·a = q` in place by Cholesky; `r` is n × n in
/// row order. None when `r` is not positive definite.
fn solve(r: &mut [Complex64], q: &mut [Complex64], n: usize) -> Option<()> {
    for i in 0..n {
        for j in 0..=i {
            let mut s = r[i * n + j];
            for k in 0..j {
                s -= r[i * n + k] * r[j * n + k].conj();
            }
            if i == j {
                if s.re <= 0.0 {
                    return None;
                }
                r[i * n + i] = Complex64::new(s.re.sqrt(), 0.0);
            } else {
                r[i * n + j] = s / r[j * n + j].re;
            }
        }
    }
    // Forward, then back, through the triangular factor.
    for i in 0..n {
        let mut s = q[i];
        for k in 0..i {
            s -= r[i * n + k] * q[k];
        }
        q[i] = s / r[i * n + i].re;
    }
    for i in (0..n).rev() {
        let mut s = q[i];
        for k in i + 1..n {
            s -= r[k * n + i].conj() * q[k];
        }
        q[i] = s / r[i * n + i].re;
    }
    Some(())
}

/// The channel's Es/N0 (dB) of a symbol of `sf` chips.
///
/// `x[n]` holds the two samples of chip `n` with the carrier removed: the
/// sample on the chip (at the main path) and the sample half a chip later.
/// `chips[n]` is the chip that was sent. None when the block is too short or
/// when the fit leaves nothing to measure.
pub fn es_n0_db(
    x: &[[Complex64; 2]],
    chips: &[Complex64],
    sf: usize,
    chip_rate: f64,
) -> Option<f64> {
    let (before, after) = span(chip_rate);
    let m = before + after + 1;
    let w = ((WINDOW_S * chip_rate).round() as usize).max(SAMPLES_A_TAP * m);
    let len = x.len().min(chips.len());
    // Sample n takes chips n − after ..= n + before: all of them must be known.
    let (first, last) = (after, len.checked_sub(before)?);
    let (mut signal, mut noise) = (0.0f64, 0.0f64);
    let mut r = vec![Complex64::new(0.0, 0.0); m * m];
    let mut start = first;
    while start + w <= last {
        r.fill(Complex64::new(0.0, 0.0));
        let mut q = [
            vec![Complex64::new(0.0, 0.0); m],
            vec![Complex64::new(0.0, 0.0); m],
        ];
        let mut power = [0.0f64; 2];
        for n in start..start + w {
            // Tap j multiplies the chip at n + before − j.
            let reg = |j: usize| chips[n + before - j];
            for i in 0..m {
                let ci = reg(i).conj();
                for j in 0..=i {
                    r[i * m + j] += ci * reg(j);
                }
                for p in 0..2 {
                    q[p][i] += ci * x[n][p];
                }
            }
            for p in 0..2 {
                power[p] += x[n][p].norm_sqr();
            }
        }
        // A little loading keeps the factor safe when a window's chips are
        // nearly dependent; it does not move the residual of a normal window.
        let load = 1e-9 * (0..m).map(|i| r[i * m + i].re).sum::<f64>() / m as f64;
        for i in 0..m {
            r[i * m + i] += load;
        }
        let mut chol = r.clone();
        let mut left = 0.0;
        let mut ok = true;
        for p in 0..2 {
            let mut a = q[p].clone();
            // The first solve factors `chol` in place; the second needs a fresh copy.
            let mut f = if p == 0 {
                std::mem::take(&mut chol)
            } else {
                r.clone()
            };
            if solve(&mut f, &mut a, m).is_none() {
                ok = false;
                break;
            }
            // The residual of a least-squares fit: Σ|x|² − Re(qᴴ·a).
            let fitted: f64 = q[p].iter().zip(&a).map(|(q, a)| (q.conj() * a).re).sum();
            left += (power[p] - fitted).max(0.0);
        }
        if ok {
            let sigma2 = left / (2 * (w - m)) as f64;
            noise += sigma2;
            signal += (power[0] + power[1]) / w as f64 - 2.0 * sigma2;
        }
        start += w;
    }
    if noise <= 0.0 || signal <= 0.0 {
        return None;
    }
    let pulse = 2.0 * (1.0 - ROLLOFF / 4.0);
    Some(10.0 * (sf as f64 * signal / (pulse * noise)).log10())
}

#[cfg(test)]
mod tests {
    use super::*;
    use decdsss_dsp::rng::Rng;

    /// A raised-cosine pulse of unit peak at `t` chips.
    fn rc(t: f64) -> f64 {
        let a = ROLLOFF;
        let sinc = if t.abs() < 1e-9 {
            1.0
        } else {
            (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t)
        };
        let d = 1.0 - (2.0 * a * t).powi(2);
        if d.abs() < 1e-9 {
            return sinc * std::f64::consts::FRAC_PI_4;
        }
        sinc * (std::f64::consts::PI * a * t).cos() / d
    }

    /// Chips through paths (delay in chips, gain) with noise of variance `s2` a
    /// sample: the two samples of each chip.
    fn through(
        chips: &[Complex64],
        paths: &[(f64, Complex64)],
        s2: f64,
        rng: &mut Rng,
    ) -> Vec<[Complex64; 2]> {
        (0..chips.len())
            .map(|n| {
                let mut out = [Complex64::new(0.0, 0.0); 2];
                for (p, o) in out.iter_mut().enumerate() {
                    let t = n as f64 + 0.5 * p as f64;
                    let near = n.saturating_sub(12)..(n + 13).min(chips.len());
                    for (k, &chip) in near.clone().zip(&chips[near]) {
                        for &(d, g) in paths {
                            *o += chip * g * rc(t - k as f64 - d);
                        }
                    }
                    *o += Complex64::new(rng.gauss(), rng.gauss()) * (s2 / 2.0).sqrt();
                }
                out
            })
            .collect()
    }

    fn chips(n: usize, rng: &mut Rng) -> Vec<Complex64> {
        let k = std::f64::consts::FRAC_1_SQRT_2;
        (0..n)
            .map(|_| {
                let b = rng.next_u32();
                Complex64::new(
                    if b & 1 == 0 { k } else { -k },
                    if b & 2 == 0 { k } else { -k },
                )
            })
            .collect()
    }

    /// One path on the chip: the figure is the spreading factor over the noise
    /// of a sample. This checks the pulse constant against a plain case.
    #[test]
    fn one_path_reads_the_true_ratio() {
        let mut rng = Rng::new(5);
        let c = chips(6000, &mut rng);
        for (sf, db) in [(1usize, 3.0f64), (2, 10.0), (4, 20.0), (16, 6.0)] {
            let s2 = sf as f64 / 10f64.powf(db / 10.0);
            let x = through(&c, &[(0.0, Complex64::new(0.6, 0.8))], s2, &mut rng);
            let got = es_n0_db(&x, &c, sf, 2400.0).unwrap();
            assert!((got - db).abs() < 0.4, "sf {sf}: {got:.2} against {db}");
        }
    }

    /// Two paths 2.5 chips apart, and a path between the samples: the figure is
    /// the sum of the paths' powers over the noise, whatever the echo.
    #[test]
    fn echoes_do_not_lower_the_figure() {
        let mut rng = Rng::new(9);
        let c = chips(6000, &mut rng);
        let paths = [
            (0.25, Complex64::new(0.8, 0.0)),
            (2.75, Complex64::new(0.0, -0.6)),
        ];
        for db in [5.0f64, 15.0, 25.0] {
            let s2 = 2.0 / 10f64.powf(db / 10.0);
            let x = through(&c, &paths, s2, &mut rng);
            let got = es_n0_db(&x, &c, 2, 2400.0).unwrap();
            assert!((got - db).abs() < 0.5, "{got:.2} against {db}");
        }
    }
}
