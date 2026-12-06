// made by CasualArclamp
//! A decision-directed chip equaliser for DS-PSK blocks, run forward and then
//! backward over a block ("coast and rewind").
//!
//! The rake and the G-RAKE know the channel only from the pilots: one symbol in
//! eight, each with the neighbouring chips' interference in it. On a channel with
//! many paths within a few chips and a low spreading factor that estimate is poor,
//! although the channel itself is steady over a tenth of a second and a linear
//! equaliser that knew it would give a clean constellation (DESIGN.md, *The
//! decision-directed equaliser*).
//!
//! This equaliser learns from every chip. Its taps are a half chip apart. It
//! equalises the chips of a symbol, takes off the scrambler, sums them and decides
//! which QPSK point was sent (a pilot is known). The decision, spread again, is
//! what the taps are then trained toward (recursive least squares). Between
//! pilots it thus coasts on its own decisions; a pilot is a decision that is
//! always right.
//!
//! A fade can make the decisions wrong and the taps follow them. So the block is
//! equalised three times: forward, backward from where the forward pass ended,
//! and forward again from where the backward pass ended. A stretch after a fade
//! is then also reached from the other side, by taps that came from good signal.
//! Each symbol is taken from the pass that had the least error around it.
//!
//! Rust note: the matrices are plain `Vec<Complex64>` in row order; there is no
//! linear-algebra crate in the workspace and the sizes are small (25 taps).

use num_complex::Complex64;

/// What the equaliser works on: a block of chips on a straight timeline.
pub struct Block<'a> {
    /// Samples for each chip: `taps` of them, a half chip apart, around the chip,
    /// with the carrier taken off. `x[chip * taps + tap]`.
    pub x: &'a [Complex64],
    pub taps: usize,
    /// The scrambler's chip for each chip, unit modulus.
    pub scr: &'a [Complex64],
    /// Chips a symbol.
    pub sf: usize,
    /// For each symbol: its value if it is known (a pilot), else `None`.
    pub known: &'a [Option<Complex64>],
    /// The memory of the least squares, in chips: a chip that long ago weighs 1/e.
    pub memory_chips: f64,
}

/// A symbol as the equaliser gives it: the estimate (a QPSK point of unit modulus
/// plus error) and the mean squared error around it.
#[derive(Clone, Copy, Debug)]
pub struct Soft {
    pub y: Complex64,
    pub var: f64,
}

/// Symbols at the start that the taps are first trained on, pilots only.
const BOOT_SYMBOLS: usize = 1600;
/// Symbols either side over which a pass's error is averaged to judge it.
const JUDGE_HALF: usize = 12;
/// Gains of the carrier loop: the phase's share of a symbol's phase error, and
/// the frequency's.
const PHASE_GAIN: f64 = 0.05;
const FREQ_GAIN: f64 = 0.001;
/// The share a pilot has in the running mean that watches which way round the
/// constellation is, and the size of that mean (of 1) at which it is believed.
const TURN_GAIN: f64 = 0.2;
const TURN_LEVEL: f64 = 0.5;

/// The nearest QPSK point of unit modulus.
fn decide(y: Complex64) -> Complex64 {
    let k = std::f64::consts::FRAC_1_SQRT_2;
    Complex64::new(k.copysign(y.re), k.copysign(y.im))
}

/// Chips between two solutions of the taps.
const SOLVE_EVERY: usize = 8;
/// What is added to the diagonal of the correlation matrix, as a share of the
/// samples' power (−20 dB). Half of a half-chip-spaced equaliser's band holds no
/// signal; without this the taps there would be free to grow on noise.
const LOADING: f64 = 0.01;

/// Least squares for ẑ = Σ conj(w)·x with a forgetting memory, and a carrier
/// loop on top. The correlations are kept and the taps solved from them every
/// few chips, with the diagonal loaded. (A recursive form that updates the
/// inverse instead was tried first: where the band is empty its inverse grows
/// without limit, and it failed in the second pass.)
#[derive(Clone)]
struct Rls {
    n: usize,
    w: Vec<Complex64>,
    /// R = Σ λᵗ x xᴴ, n × n, and q = Σ λᵗ x d*.
    r: Vec<Complex64>,
    q: Vec<Complex64>,
    lambda: f64,
    /// Updates since the taps were solved.
    since: usize,
    /// Scratch for the solve.
    chol: Vec<Complex64>,
    /// The carrier's phase and its advance a symbol, radians.
    phase: f64,
    dphase: f64,
    /// The mean of the last pilots' estimates over what was sent: 1 when the
    /// constellation is the right way round.
    turn: Complex64,
}

impl Rls {
    /// Turns the equaliser's output by −`theta`: the taps, and the correlation
    /// they are solved from (its targets were turned by `theta`).
    fn rotate(&mut self, theta: f64) {
        let r = Complex64::from_polar(1.0, theta);
        self.w.iter_mut().for_each(|w| *w *= r);
        self.q.iter_mut().for_each(|q| *q *= r);
    }

    fn new(n: usize, memory_chips: f64) -> Rls {
        let zero = Complex64::new(0.0, 0.0);
        Rls {
            n,
            w: vec![zero; n],
            r: vec![zero; n * n],
            q: vec![zero; n],
            lambda: (-1.0 / memory_chips.max(8.0)).exp(),
            since: 0,
            chol: vec![zero; n * n],
            phase: 0.0,
            dphase: 0.0,
            turn: Complex64::new(1.0, 0.0),
        }
    }

    fn output(&self, x: &[Complex64]) -> Complex64 {
        self.w.iter().zip(x).map(|(w, x)| w.conj() * x).sum()
    }

    /// Trains toward `d` for the samples `x`.
    fn update(&mut self, x: &[Complex64], d: Complex64) {
        let (n, lambda) = (self.n, self.lambda);
        for i in 0..n {
            // The lower triangle is enough: R is Hermitian.
            for j in 0..=i {
                let v = &mut self.r[i * n + j];
                *v = *v * lambda + x[i] * x[j].conj();
            }
            self.q[i] = self.q[i] * lambda + x[i] * d.conj();
        }
        self.since += 1;
        if self.since >= SOLVE_EVERY {
            self.solve();
        }
    }

    /// Solves (R + δI) w = q by Cholesky. The samples have unit power, so the sum
    /// of the weights λᵗ is the power on R's diagonal; δ is `LOADING` of that.
    fn solve(&mut self) {
        self.since = 0;
        let n = self.n;
        let delta = LOADING / (1.0 - self.lambda).max(1e-6);
        let l = &mut self.chol;
        for i in 0..n {
            for j in 0..=i {
                let mut sum = self.r[i * n + j];
                for k in 0..j {
                    sum -= l[i * n + k] * l[j * n + k].conj();
                }
                if i == j {
                    // Positive by construction (R is a sum of x xᴴ, plus δ); the
                    // floor only guards against rounding.
                    l[i * n + i] = Complex64::new((sum.re + delta).max(1e-12).sqrt(), 0.0);
                } else {
                    l[i * n + j] = sum / l[j * n + j].re;
                }
            }
        }
        // L y = q, then Lᴴ w = y.
        for i in 0..n {
            let mut sum = self.q[i];
            for k in 0..i {
                sum -= l[i * n + k] * self.w[k];
            }
            self.w[i] = sum / l[i * n + i].re;
        }
        for i in (0..n).rev() {
            let mut sum = self.w[i];
            for k in i + 1..n {
                sum -= l[k * n + i].conj() * self.w[k];
            }
            self.w[i] = sum / l[i * n + i].re;
        }
    }
}

/// One pass over the symbols in `order`. With `pilots_only` nothing is decided:
/// the taps train on the known symbols alone. Returns each visited symbol's
/// estimate and its squared error against the decision.
fn pass(
    b: &Block,
    rls: &mut Rls,
    order: impl Iterator<Item = usize>,
    backward: bool,
    pilots_only: bool,
    out: &mut [(Complex64, f64)],
) {
    let (n, sf) = (b.taps, b.sf);
    let mut turned = vec![Complex64::new(0.0, 0.0); n * sf];
    for s in order {
        if pilots_only && b.known[s].is_none() {
            // The carrier still turns across the symbols passed over.
            rls.phase += rls.dphase;
            continue;
        }
        let rot = Complex64::from_polar(1.0, -rls.phase);
        let mut y = Complex64::new(0.0, 0.0);
        for c in 0..sf {
            let chip = s * sf + c;
            let x = &b.x[chip * n..(chip + 1) * n];
            let t = &mut turned[c * n..(c + 1) * n];
            for (t, x) in t.iter_mut().zip(x) {
                *t = x * rot;
            }
            y += rls.output(t) * b.scr[chip].conj();
        }
        y /= sf as f64;
        let d = b.known[s].unwrap_or_else(|| decide(y));
        out[s] = (y, (y - d).norm_sqr());
        // Decisions alone cannot tell which way round the constellation is: taps
        // that found the signal by themselves (after a fade, or at the start) can
        // sit a quarter or a half turn out, every decision consistent and every
        // pilot wrong. The pilots say so, and the taps are turned back.
        if !pilots_only && b.known[s].is_some() {
            rls.turn += (y * d.conj() - rls.turn) * TURN_GAIN;
            let quarter = (rls.turn.arg() / std::f64::consts::FRAC_PI_2).round();
            if quarter != 0.0 && rls.turn.norm() > TURN_LEVEL {
                rls.rotate(quarter * std::f64::consts::FRAC_PI_2);
                rls.turn = Complex64::new(1.0, 0.0);
            }
        }
        // Chips in the order the pass meets them.
        for k in 0..sf {
            let c = if backward { sf - 1 - k } else { k };
            rls.update(&turned[c * n..(c + 1) * n], d * b.scr[s * sf + c]);
        }
        // The carrier loop: what is left of the phase after the taps.
        // Not while the taps are first found (they would chase a phase that the
        // loop moves at random), and not on an estimate too small to have a phase.
        let err = (y * d.conj()).arg();
        if !pilots_only && y.norm_sqr() > 0.25 {
            rls.dphase += FREQ_GAIN * err;
            rls.phase += PHASE_GAIN * err;
        }
        rls.phase += rls.dphase;
    }
}

/// The mean of `e` over `JUDGE_HALF` symbols either side of each symbol.
fn smoothed(e: &[f64]) -> Vec<f64> {
    let mut sums = vec![0.0; e.len() + 1];
    for (i, v) in e.iter().enumerate() {
        sums[i + 1] = sums[i] + v;
    }
    (0..e.len())
        .map(|i| {
            let (a, z) = (
                i.saturating_sub(JUDGE_HALF),
                (i + JUDGE_HALF + 1).min(e.len()),
            );
            (sums[z] - sums[a]) / (z - a) as f64
        })
        .collect()
}

/// Equalises a block: every symbol's estimate and the error around it.
pub fn equalise(b: &Block) -> Vec<Soft> {
    let symbols = b.known.len();
    debug_assert_eq!(b.x.len(), symbols * b.sf * b.taps);
    let mut rls = Rls::new(b.taps, b.memory_chips);
    // First the pilots of the block's start alone, with a long memory: a rough set
    // of taps for the decisions to start from.
    let boot = symbols.min(BOOT_SYMBOLS);
    let mut scratch = vec![(Complex64::new(0.0, 0.0), 0.0); symbols];
    let memory = rls.lambda;
    rls.lambda = memory.max(0.999);
    pass(b, &mut rls, 0..boot, false, true, &mut scratch);
    rls.lambda = memory;
    rls.phase = 0.0;
    rls.dphase = 0.0;

    let mut passes = Vec::with_capacity(3);
    for backward in [false, true, false] {
        let mut out = vec![(Complex64::new(0.0, 0.0), 0.0); symbols];
        if backward {
            // Time runs the other way: so does the carrier's turn.
            rls.dphase = -rls.dphase;
            pass(b, &mut rls, (0..symbols).rev(), true, false, &mut out);
            rls.dphase = -rls.dphase;
        } else {
            pass(b, &mut rls, 0..symbols, false, false, &mut out);
        }
        let judged = smoothed(&out.iter().map(|o| o.1).collect::<Vec<_>>());
        passes.push((out, judged));
    }
    (0..symbols)
        .map(|s| {
            let best = passes
                .iter()
                .min_by(|a, b| a.1[s].total_cmp(&b.1[s]))
                .expect("three passes");
            Soft {
                y: best.0[s].0,
                var: best.1[s],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use decdsss_dsp::rng::Rng;

    /// A block of random QPSK symbols, a pilot every eighth, spread by `sf` with a
    /// random QPSK scrambler, through `paths` (delay in half chips, gain) that the
    /// function `fade` scales over time (0 to 1 through the block), plus noise.
    fn block(
        sf: usize,
        symbols: usize,
        paths: &[(usize, Complex64)],
        fade: impl Fn(f64) -> f64,
        sigma: f64,
        seed: u64,
    ) -> (
        Vec<Complex64>,
        Vec<Complex64>,
        Vec<Option<Complex64>>,
        Vec<Complex64>,
    ) {
        let mut rng = Rng::new(seed);
        let k = std::f64::consts::FRAC_1_SQRT_2;
        let mut qpsk = || {
            Complex64::new(
                if rng.bit() == 0 { k } else { -k },
                if rng.bit() == 0 { k } else { -k },
            )
        };
        let sent: Vec<Complex64> = (0..symbols).map(|_| qpsk()).collect();
        let scr: Vec<Complex64> = (0..symbols * sf).map(|_| qpsk()).collect();
        let known: Vec<Option<Complex64>> = sent
            .iter()
            .enumerate()
            .map(|(s, &d)| (s % 8 == 0).then_some(d))
            .collect();
        // The line at two samples a chip: each chip on the even samples.
        let chips = symbols * sf;
        let mut line = vec![Complex64::new(0.0, 0.0); 2 * chips + 64];
        for c in 0..chips {
            let a = fade(c as f64 / chips as f64);
            for &(delay, gain) in paths {
                line[2 * c + delay] += sent[c / sf] * scr[c] * gain * a;
            }
        }
        for v in line.iter_mut() {
            let g = rng.cgauss();
            *v += Complex64::new(f64::from(g.re), f64::from(g.im)) * sigma;
        }
        // 13 taps: half chips −4 to +8 around each chip.
        let taps = 13;
        let mut x = vec![Complex64::new(0.0, 0.0); chips * taps];
        for c in 0..chips {
            for t in 0..taps {
                let i = (2 * c + t) as i64 - 4;
                if i >= 0 {
                    x[c * taps + t] = line[i as usize];
                }
            }
        }
        (x, scr, known, sent)
    }

    fn errors(soft: &[Soft], sent: &[Complex64]) -> usize {
        soft.iter()
            .zip(sent)
            .filter(|(s, d)| decide(s.y) != **d)
            .count()
    }

    #[test]
    fn two_paths_a_chip_apart_are_equalised() {
        // The second path is 6 dB down. A rake's chip SIR stops at
        // (1 + ¼)² / (2·¼) = 3.1, 4.9 dB, here (DESIGN.md, G-RAKE); the symbols
        // must come out clean. (Two equal paths put a null in the band, and a
        // linear equaliser of 13 taps cannot undo that.)
        let paths = [(0, Complex64::new(1.0, 0.0)), (2, Complex64::new(0.0, 0.5))];
        for sf in [1, 2, 4] {
            let (x, scr, known, sent) = block(sf, 2400 / sf, &paths, |_| 1.0, 0.05, 7);
            let b = Block {
                x: &x,
                taps: 13,
                scr: &scr,
                sf,
                known: &known,
                memory_chips: 150.0,
            };
            let soft = equalise(&b);
            assert_eq!(errors(&soft, &sent), 0, "sf {sf}");
            let var = soft.iter().map(|s| s.var).sum::<f64>() / soft.len() as f64;
            assert!(var < 0.05, "sf {sf}: error power {var}");
        }
    }

    #[test]
    fn taps_that_start_the_wrong_way_round_are_turned_back() {
        // No signal in the first third, where the taps are first trained: they
        // then find the signal from its decisions alone, any quarter turn round.
        // Whatever the seed, the pilots must bring every pass the right way.
        let paths = [(0, Complex64::new(1.0, 0.0)), (2, Complex64::new(0.0, 0.5))];
        let fade = |t: f64| if t < 0.33 { 0.0 } else { 1.0 };
        for seed in 1..=8 {
            let (x, scr, known, sent) = block(2, 2400, &paths, fade, 0.05, seed);
            let b = Block {
                x: &x,
                taps: 13,
                scr: &scr,
                sf: 2,
                known: &known,
                memory_chips: 150.0,
            };
            let soft = equalise(&b);
            let wrong = soft
                .iter()
                .zip(&sent)
                .skip(900)
                .filter(|(s, d)| decide(s.y) != **d)
                .count();
            assert_eq!(wrong, 0, "seed {seed}");
        }
    }

    #[test]
    fn a_fade_in_the_middle_costs_only_the_fade() {
        // The signal is gone for the middle tenth of the block. The symbols after
        // it are reached from the end, by the backward pass.
        let paths = [(0, Complex64::new(1.0, 0.0)), (3, Complex64::new(0.3, 0.3))];
        let fade = |t: f64| if (0.45..0.55).contains(&t) { 0.0 } else { 1.0 };
        let (x, scr, known, sent) = block(2, 2400, &paths, fade, 0.05, 11);
        let b = Block {
            x: &x,
            taps: 13,
            scr: &scr,
            sf: 2,
            known: &known,
            memory_chips: 150.0,
        };
        let soft = equalise(&b);
        let outside: usize = soft
            .iter()
            .zip(&sent)
            .enumerate()
            .filter(|(s, _)| !(0.44..0.56).contains(&(*s as f64 / 2400.0)))
            .filter(|(_, (s, d))| decide(s.y) != **d)
            .count();
        assert_eq!(outside, 0);
        // And inside the fade the error says so.
        assert!(soft[1200].var > 0.5, "{}", soft[1200].var);
    }
}
