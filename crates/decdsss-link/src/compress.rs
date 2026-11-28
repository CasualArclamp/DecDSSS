// made by CasualArclamp
//! Lossless compression of a file before it is sent. The sender tries LZMA2
//! (`lzma-rust2`, a port of XZ for Java) and PPMd variant I (`ppmd-rust`, a port
//! of the 7-Zip PPMd8 code, which is from Dmitry Shkarin's public-domain PPMd)
//! at a few model orders, and keeps the smallest. PPMd usually wins on text and
//! HTML, LZMA2 on binary files with long repeats. Data that does not get
//! smaller (JPEG, ZIP, Opus) is sent as it is: see `container::pack_auto`.

use std::io::{Read, Write};

use lzma_rust2::{Lzma2Options, Lzma2Reader, Lzma2Writer};
use ppmd_rust::{Ppmd8Decoder, Ppmd8Encoder, RestoreMethod};

/// The largest file the receiver will expand. A guard against a header that
/// asks for a huge buffer; HF files are far smaller than this.
pub const MAX_ORIGINAL: usize = 64 << 20;

/// The largest file the sender tries to compress. Above this it goes plain:
/// compression takes seconds at this size, and 2 MiB is already hours of air
/// time at the 2520 bit/s of DS1 3/4 on 2.4 kHz (derived: 2^24 bits / 2520 = 1.8 h).
pub const MAX_TRY: usize = 2 << 20;

/// Largest model or dictionary, as a power of two, the receiver will allocate
/// (64 MiB).
const MAX_LOG2: u8 = 26;

/// A compression method and its parameters, as the container stores them in
/// three bytes: the method, then two parameter bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// LZMA2 with a dictionary of `2^dict_log2` bytes.
    Lzma2 { dict_log2: u8 },
    /// PPMd variant I (PPMd8), model order `order`, `2^mem_log2` bytes of model,
    /// restart when the model is full.
    Ppmd8 { order: u8, mem_log2: u8 },
}

impl Method {
    /// The three container bytes.
    pub fn to_bytes(self) -> [u8; 3] {
        match self {
            Method::Lzma2 { dict_log2 } => [1, dict_log2, 0],
            Method::Ppmd8 { order, mem_log2 } => [2, order, mem_log2],
        }
    }

    /// The method the three container bytes name, if it is one this program
    /// knows and its sizes are within the receiver's limits.
    pub fn from_bytes(b: [u8; 3]) -> Option<Method> {
        match b {
            [1, d, _] if (12..=MAX_LOG2).contains(&d) => Some(Method::Lzma2 { dict_log2: d }),
            [2, o, m]
                if (ppmd_rust::PPMD8_MIN_ORDER..=ppmd_rust::PPMD8_MAX_ORDER)
                    .contains(&u32::from(o))
                    && (12..=MAX_LOG2).contains(&m) =>
            {
                Some(Method::Ppmd8 {
                    order: o,
                    mem_log2: m,
                })
            }
            _ => None,
        }
    }

    /// A short name for logs and the UI.
    pub fn label(self) -> &'static str {
        match self {
            Method::Lzma2 { .. } => "LZMA2",
            Method::Ppmd8 { .. } => "PPMd",
        }
    }
}

/// The smallest power of two of at least `n` bytes, as a log2, held between
/// 2^12 (4 KiB) and 2^`MAX_LOG2`. A dictionary or model the size of the file
/// does as well as a larger one and costs the receiver less memory.
fn log2_for(n: usize, extra: u32) -> u8 {
    let bits = usize::BITS - n.max(1).saturating_sub(1).leading_zeros();
    (bits + extra).clamp(12, u32::from(MAX_LOG2)) as u8
}

/// Compresses `data` with `method`. `None` if the codec refuses its settings.
pub fn compress(method: Method, data: &[u8]) -> Option<Vec<u8>> {
    match method {
        Method::Lzma2 { dict_log2 } => {
            let mut opts = Lzma2Options::with_preset(9);
            opts.lzma_options.dict_size = 1 << dict_log2;
            let mut w = Lzma2Writer::new(Vec::new(), opts);
            w.write_all(data).ok()?;
            w.finish().ok()
        }
        Method::Ppmd8 { order, mem_log2 } => {
            let mut e = Ppmd8Encoder::new(
                Vec::new(),
                u32::from(order),
                1 << mem_log2,
                RestoreMethod::Restart,
            )
            .ok()?;
            e.write_all(data).ok()?;
            // No end marker: the container stores the original length.
            e.finish(false).ok()
        }
    }
}

/// Expands `packed` to `len` bytes. `None` if it is not a valid stream for
/// `method` or comes out short.
pub fn expand(method: Method, packed: &[u8], len: usize) -> Option<Vec<u8>> {
    if len > MAX_ORIGINAL {
        return None;
    }
    let mut out = vec![0u8; len];
    match method {
        Method::Lzma2 { dict_log2 } => {
            let mut r = Lzma2Reader::new(packed, 1 << dict_log2, None);
            r.read_exact(&mut out).ok()?;
        }
        Method::Ppmd8 { order, mem_log2 } => {
            let mut d = Ppmd8Decoder::new(
                packed,
                u32::from(order),
                1 << mem_log2,
                RestoreMethod::Restart,
            )
            .ok()?;
            d.read_exact(&mut out).ok()?;
        }
    }
    Some(out)
}

/// The methods the sender tries on a file of `n` bytes: LZMA2, and PPMd at
/// orders 3 to 16, from short chat (low orders learn fastest) to long,
/// repetitive HTML (high orders). The PPMd model gets 64 times the file size
/// (up to 64 MiB). Measured (`measure_sizes`): a model of 4 times the size
/// left 600 bytes of DESIGN.md at 435 bytes, 16 or 64 times at 377; at 64
/// times, orders 6 and 8 beat order 4 by 2 to 7 % on files of 80 to 150 kB.
pub fn candidates(n: usize) -> Vec<Method> {
    let mem_log2 = log2_for(n, 6);
    let mut v = vec![Method::Lzma2 {
        dict_log2: log2_for(n, 0),
    }];
    v.extend([3, 4, 6, 8, 16].map(|order| Method::Ppmd8 { order, mem_log2 }));
    v
}

/// The smallest compressed form of `data` and its method, tried over
/// `candidates` in parallel threads. Each result is expanded again and checked
/// before it is accepted, so a codec fault cannot send a broken file. `None`
/// if no method makes it smaller.
pub fn best(data: &[u8]) -> Option<(Method, Vec<u8>)> {
    if data.is_empty() || data.len() > MAX_TRY {
        return None;
    }
    // `std::thread::scope` lets the threads borrow `data` without copying it:
    // they all end before the scope returns.
    let results: Vec<(Method, Vec<u8>)> = std::thread::scope(|s| {
        let handles: Vec<_> = candidates(data.len())
            .into_iter()
            .map(|m| s.spawn(move || compress(m, data).map(|c| (m, c))))
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect()
    });
    results
        .into_iter()
        .filter(|(_, c)| c.len() < data.len())
        .min_by_key(|(_, c)| c.len())
        .filter(|(m, c)| expand(*m, c, data.len()).as_deref() == Some(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html() -> Vec<u8> {
        let mut s = String::from("<!doctype html><html><head><title>Log</title></head><body>\n");
        for i in 0..200 {
            s += &format!(
                "<tr><td class=\"call\">VK{}ABC</td><td class=\"freq\">7.0{:02}</td><td>DS8 1/2</td></tr>\n",
                i % 10,
                i % 97
            );
        }
        s += "</body></html>\n";
        s.into_bytes()
    }

    #[test]
    fn every_method_round_trips() {
        let data = html();
        for m in candidates(data.len()) {
            let c = compress(m, &data).unwrap();
            assert_eq!(expand(m, &c, data.len()).unwrap(), data, "{m:?}");
            assert_eq!(Method::from_bytes(m.to_bytes()), Some(m));
        }
    }

    #[test]
    fn text_gets_much_smaller() {
        let data = html();
        let (m, c) = best(&data).unwrap();
        assert!(
            c.len() * 5 < data.len(),
            "{m:?}: {} of {}",
            c.len(),
            data.len()
        );
    }

    #[test]
    fn short_chat_gets_smaller() {
        let msg = b"CQ CQ CQ de VK2ABC VK2ABC VK2ABC, 2.4 kHz DS8 1/2, pse K. Rig FT-710, 50 W into a dipole.";
        let (_, c) = best(msg).unwrap();
        assert!(c.len() < msg.len());
    }

    #[test]
    fn noise_is_left_alone() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let data: Vec<u8> = (0..4000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect();
        assert_eq!(best(&data), None);
    }

    /// Prints the size each method gives for files of this repository (the
    /// figures in DESIGN.md). `cargo test -p decdsss-link --release -- --ignored
    /// measure --nocapture`
    #[test]
    #[ignore]
    fn measure_sizes() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
        for f in [
            "docs/DESIGN.md",
            "Cargo.lock",
            "apps/decdsss-gui/src/tx.rs",
            "docs/gui-demo.png",
        ] {
            let data = std::fs::read(format!("{root}{f}")).unwrap();
            let data = &data[..data.len().min(MAX_TRY)];
            for n in [600, 6000, data.len()] {
                let d = &data[..n.min(data.len())];
                let sizes: Vec<String> = candidates(d.len())
                    .into_iter()
                    .map(|m| format!("{m:?} {}", compress(m, d).unwrap().len()))
                    .collect();
                println!("{f} {}: {}", d.len(), sizes.join(", "));
            }
        }
    }

    #[test]
    fn bad_streams_and_settings_are_refused() {
        assert_eq!(Method::from_bytes([9, 20, 0]), None);
        assert_eq!(Method::from_bytes([1, 40, 0]), None, "dictionary too large");
        assert_eq!(Method::from_bytes([2, 1, 20]), None, "order too low");
        let m = Method::Lzma2 { dict_log2: 16 };
        assert_eq!(expand(m, b"not lzma", 100), None);
        assert_eq!(expand(m, b"", MAX_ORIGINAL + 1), None);
    }
}
