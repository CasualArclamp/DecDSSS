// made by CasualArclamp
//! Reception statistics for a radiogram page: a JavaScript file beside the
//! received file, which the page loads and shows.
//!
//! The idea and the first object are from EasyDRF by Daz Man (`Logging.cpp`,
//! GPL-2.0-or-later, <https://github.com/DazDSP/EasyDRF>). EasyDRF writes
//! `data00={ok:..,SNRav:..,SNRmax:..,ts:..,gs:..,ps:..};` to `NAME.js` while a
//! file named `RNEI…`, `RCAR…` or `SWRG…` arrives. The HTML pages of the RNEI-RRR
//! broadcasts load that file once a second and print the numbers. No code is
//! copied: the file-name rule and the line are written again here, so those
//! pages work with DecDSSS with no change.
//!
//! This module adds a second object in the same file, `decdsssNN`, with what
//! EasyDRF does not give: the station and mode, the SNR margin, the carrier
//! offset, the number of paths, a map of every frame and the history of each
//! block. A page that does not know it is not disturbed by it.
//!
//! A [`StatsBook`] has no clock and writes no file by itself. The program gives
//! it the events and writes what [`StatsBook::take_dirty`] returns.

use decdsss_core::Mode;
use decdsss_phy::framing::Header;
use decdsss_phy::rx::payload::BlockResult;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

/// Objects in one file at most (EasyDRF: `DMobjectnum` is 0 to 29).
pub const MAX_OBJECTS: usize = 30;
/// Blocks of history kept for one transmission. The oldest go first.
const HISTORY_MAX: usize = 4000;

/// Where the statistics of a file go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// Name of the JavaScript file.
    pub js: String,
    /// Which object in it: `data00` is 0.
    pub index: usize,
    /// Objects the file always has (1, or 21 for a `SWRG` set).
    pub count: usize,
}

/// The EasyDRF rule. A file gets statistics only if its name starts with `RNEI`,
/// `RCAR` or `SWRG` (capitals):
///
/// - `RNEI31.html` and `RCAR-x.htm` write `data00` to the same name with `.js`
///   (the page loads the file that has its own name);
/// - `SWRG-123-07.jpg` is object 7 of `SWRG-123.js`, which always has `data00` to
///   `data20`.
///
/// A last `.lz` (EasyDRF's compression) does not count as part of the name.
pub fn target(name: &str) -> Option<Target> {
    let name = match name.len().checked_sub(3) {
        Some(n) if name.is_char_boundary(n) && name[n..].eq_ignore_ascii_case(".lz") => &name[..n],
        _ => name,
    };
    if name.starts_with("SWRG") {
        let dash = name.rfind('-')?;
        // Two digits follow the last dash; a character that is not a digit is 0.
        let digit = |i: usize| {
            name.as_bytes()
                .get(dash + i)
                .map_or(0, |b| usize::from(b.saturating_sub(b'0').min(9)))
        };
        let index = digit(1) * 10 + digit(2);
        (dash > 0 && index < MAX_OBJECTS).then(|| Target {
            js: format!("{}.js", &name[..dash]),
            index,
            count: 21,
        })
    } else if name.starts_with("RNEI") || name.starts_with("RCAR") {
        let dot = name.rfind('.')?;
        Some(Target {
            js: format!("{}.js", &name[..dot]),
            index: 0,
            count: 1,
        })
    } else {
        None
    }
}

/// What is known of one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    /// Its block has not come.
    Waiting,
    Good,
    /// Its block came and the frame did not decode.
    Lost,
}

/// One block as it was received.
#[derive(Clone, Debug)]
struct Point {
    t: f64,
    source: usize,
    snr_db: f64,
    carrier_hz: f64,
    paths: usize,
    good: usize,
    lost: usize,
}

struct Session {
    call: String,
    session: u8,
    mode: Mode,
    depth: usize,
    band: String,
    info_bit_rate: f64,
    /// In-band SNR is the Es/N0 of a block plus this, dB.
    snr_from_es_db: f64,
    /// Eb/N0 is the Es/N0 of a block plus this, dB.
    ebn0_from_es_db: f64,
    /// Eb/N0 the mode needs, dB, and whether that is a measurement.
    needs_db: (f64, bool),
    frames: Vec<Frame>,
    /// Frames in the transmission, from the header (0 if it does not say).
    total: usize,
    /// One past the newest frame of the newest block.
    pos: usize,
    /// Frames that rebuild the file: the data frames are the first `need`.
    need: usize,
    /// The file's name on disk, once the front of the file gave it.
    disk_name: Option<String>,
    saved: bool,
    bytes: usize,
    ended: bool,
    sources: Vec<String>,
    history: Vec<Point>,
    /// Blocks in all, with the ones the history has dropped.
    blocks: usize,
    es_sum_db: f64,
    es_max_db: f64,
    es_min_db: f64,
    first_t: f64,
    last_t: f64,
}

impl Session {
    fn good(&self) -> usize {
        self.frames.iter().filter(|&&f| f == Frame::Good).count()
    }

    fn lost(&self) -> usize {
        self.frames.iter().filter(|&&f| f == Frame::Lost).count()
    }

    /// Frames in the transmission: the header's count, or as far as they have come.
    fn total(&self) -> usize {
        self.total.max(self.frames.len())
    }

    /// Data frames that did not arrive, which the coded frames made again.
    fn rebuilt(&self) -> usize {
        if !self.saved {
            return 0;
        }
        (0..self.need)
            .filter(|&i| self.frames.get(i) != Some(&Frame::Good))
            .count()
    }

    fn es_mean_db(&self) -> f64 {
        if self.blocks == 0 {
            0.0
        } else {
            self.es_sum_db / self.blocks as f64
        }
    }

    /// The EasyDRF line. `ts`, `gs` and `ps` are frames here (segments there). The
    /// SNR is the in-band SNR, which is the nearest to the SNR EasyDRF shows.
    fn easydrf(&self, index: usize, out: &mut String) {
        let (av, max) = if self.blocks == 0 {
            (0.0, 0.0)
        } else {
            (
                self.es_mean_db() + self.snr_from_es_db,
                self.es_max_db + self.snr_from_es_db,
            )
        };
        let _ = write!(
            out,
            "data{index:02}={{ok:{},SNRav:{av:.1},SNRmax:{max:.1},ts:{},gs:{},ps:{}}};\r\n",
            u8::from(self.saved),
            self.total(),
            self.good(),
            self.pos
        );
    }

    fn rich(&self, index: usize, rx: &str, written: u64, out: &mut String) {
        let s = self.snr_from_es_db;
        let ebn0 = self.es_mean_db() + self.ebn0_from_es_db;
        let last = self.history.last().map_or(0.0, |p| p.snr_db + s);
        let n = self.history.len().max(1) as f64;
        let carrier = |f: fn(f64, f64) -> f64, start: f64| {
            self.history.iter().map(|p| p.carrier_hz).fold(start, f)
        };
        let (c_min, c_max) = if self.history.is_empty() {
            (0.0, 0.0)
        } else {
            (carrier(f64::min, f64::MAX), carrier(f64::max, f64::MIN))
        };
        let c_av = self.history.iter().map(|p| p.carrier_hz).sum::<f64>() / n;
        let p_av = self.history.iter().map(|p| p.paths as f64).sum::<f64>() / n;
        let p_max = self.history.iter().map(|p| p.paths).max().unwrap_or(0);
        // One character a frame: g good, x lost, r made again from the coded
        // frames, and a dot where the block has not come.
        let map: String = (0..self.total())
            .map(|i| match self.frames.get(i) {
                Some(Frame::Good) => 'g',
                _ if self.saved && i < self.need => 'r',
                Some(Frame::Lost) => 'x',
                _ => '.',
            })
            .collect();
        let _ = write!(
            out,
            "decdsss{index:02}={{v:1,rx:{},file:{},saved:{},bytes:{},call:{},session:{},\
             mode:{},depth:{},band:{},bitrate:{:.1},sources:[{}],\r\n\
             snr:{{av:{:.1},max:{:.1},min:{:.1},last:{last:.1},es:{:.1},ebn0:{ebn0:.1},\
             needs:{:.1},measured:{},margin:{:.1}}},\r\n\
             carrier:{{av:{:.2},min:{:.2},max:{:.2}}},paths:{{av:{p_av:.1},max:{p_max}}},\r\n\
             frames:{{total:{},good:{},lost:{},need:{},pos:{},rebuilt:{},map:{}}},\r\n\
             time:{{first:{:.1},last:{:.1},written:{written},ended:{}}},\r\n\
             hist:{{",
            js_string(rx),
            js_string(self.disk_name.as_deref().unwrap_or("")),
            self.saved,
            self.bytes,
            js_string(&self.call),
            self.session,
            js_string(&self.mode.to_string()),
            self.depth,
            js_string(&self.band),
            self.info_bit_rate,
            self.sources
                .iter()
                .map(|s| js_string(s))
                .collect::<Vec<_>>()
                .join(","),
            self.es_mean_db() + s,
            if self.blocks == 0 {
                0.0
            } else {
                self.es_max_db + s
            },
            if self.blocks == 0 {
                0.0
            } else {
                self.es_min_db + s
            },
            self.es_mean_db(),
            self.needs_db.0,
            self.needs_db.1,
            ebn0 - self.needs_db.0,
            no_minus_zero(c_av),
            no_minus_zero(c_min),
            no_minus_zero(c_max),
            self.total(),
            self.good(),
            self.lost(),
            self.need,
            self.pos,
            self.rebuilt(),
            js_string(&map),
            self.first_t,
            self.last_t,
            self.ended,
        );
        // The history as one array a quantity: shorter than an object a block.
        let column = |out: &mut String, name: &str, f: &dyn Fn(&Point) -> String| {
            let v: Vec<String> = self.history.iter().map(f).collect();
            let _ = write!(out, "{name}:[{}]", v.join(","));
        };
        column(out, "t", &|p| format!("{:.1}", p.t));
        out.push(',');
        column(out, "snr", &|p| format!("{:.1}", p.snr_db + s));
        out.push(',');
        column(out, "carrier", &|p| {
            format!("{:.2}", no_minus_zero(p.carrier_hz))
        });
        out.push(',');
        column(out, "paths", &|p| p.paths.to_string());
        out.push(',');
        column(out, "good", &|p| p.good.to_string());
        out.push(',');
        column(out, "lost", &|p| p.lost.to_string());
        out.push(',');
        column(out, "src", &|p| p.source.to_string());
        out.push_str("}};\r\n");
    }
}

/// A value that prints as `-0.00` at two decimals prints as `0.00`.
fn no_minus_zero(x: f64) -> f64 {
    if x.abs() < 0.005 { 0.0 } else { x }
}

/// A JavaScript string literal. The text is from the air (a callsign, a file
/// name), so everything that is not a plain character is escaped.
fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            'a'..='z'
            | 'A'..='Z'
            | '0'..='9'
            | ' '
            | '.'
            | '-'
            | '_'
            | '/'
            | '('
            | ')'
            | ':'
            | '+'
            | ',' => out.push(c),
            _ => {
                // `encode_utf16` gives one or two 16-bit units, as `\uXXXX` wants.
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{u:04x}");
                }
            }
        }
    }
    out.push('"');
    out
}

/// How well one file was received: a row of the report of all files.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportRow {
    /// The name of the file on disk.
    pub name: String,
    pub call: String,
    /// The file is complete and saved.
    pub saved: bool,
    /// The station sent its end mark.
    pub ended: bool,
    /// Frames that decoded, frames that did not, and frames the erasure code
    /// made again.
    pub good: usize,
    pub lost: usize,
    pub rebuilt: usize,
    /// In-band SNR, mean and maximum, dB.
    pub snr_db: f64,
    pub snr_max_db: f64,
    /// Mean Eb/N0 above what the mode needs, dB.
    pub margin_db: f64,
}

/// The statistics of every transmission a receiver has heard.
pub struct StatsBook {
    rx: String,
    sessions: BTreeMap<(String, u8), Session>,
    dirty: BTreeSet<(String, u8)>,
}

impl StatsBook {
    /// `rx` names the receiver in the file, for example `DecDSSS 0.0.13`.
    pub fn new(rx: &str) -> StatsBook {
        StatsBook {
            rx: rx.to_string(),
            sessions: BTreeMap::new(),
            dirty: BTreeSet::new(),
        }
    }

    /// A block was decoded at time `t` (seconds of audio). `source` tells one
    /// recording or sideband branch from another ("" if there is only one), and
    /// `band` is the label of the band that heard it.
    pub fn block(&mut self, t: f64, source: &str, band: &str, header: &Header, r: &BlockResult) {
        let key = (header.call.clone(), header.session);
        let s = self.sessions.entry(key.clone()).or_insert_with(|| {
            let mode = header.mode;
            let p = header.profile;
            Session {
                call: header.call.clone(),
                session: header.session,
                mode,
                depth: header.depth,
                band: band.to_string(),
                info_bit_rate: mode.info_bit_rate(p),
                ebn0_from_es_db: mode.ebn0_from_es_db(0.0),
                snr_from_es_db: mode.ebn0_from_es_db(0.0) + mode.snr_offset_db(p),
                needs_db: mode.ebn0_needed_db(p),
                frames: Vec::new(),
                total: 0,
                pos: 0,
                need: 0,
                disk_name: None,
                saved: false,
                bytes: 0,
                ended: false,
                sources: Vec::new(),
                history: Vec::new(),
                blocks: 0,
                es_sum_db: 0.0,
                es_max_db: f64::MIN,
                es_min_db: f64::MAX,
                first_t: t,
                last_t: t,
            }
        });
        s.total = s.total.max(usize::from(header.total_frames));
        // The frames of a file carry their own number and the count of data frames
        // (`send::frame`). A short last block of a pass is filled with zero frames,
        // which have a count of 0: they are not frames of the file. Speech frames
        // have no number, so their place in the block gives it.
        let numbered = crate::voice::codec_of(header.ptype).is_none();
        let limit = if s.total > 0 { s.total } else { usize::MAX };
        let mark = |frames: &mut Vec<Frame>, n: usize, state: Frame| {
            if n >= limit {
                return;
            }
            if frames.len() <= n {
                frames.resize(n + 1, Frame::Waiting);
            }
            // A frame that one branch or one recording decoded stays good.
            if state == Frame::Good || frames[n] == Frame::Waiting {
                frames[n] = state;
            }
        };
        let (mut good, mut lost) = (0, 0);
        for (i, f) in r.frames.iter().enumerate() {
            match f {
                Some(data) if numbered => {
                    if data.len() >= crate::send::FRAME_META
                        && u16::from_le_bytes([data[2], data[3]]) != 0
                    {
                        let n = usize::from(u16::from_le_bytes([data[0], data[1]]));
                        mark(&mut s.frames, n, Frame::Good);
                        good += 1;
                    }
                }
                Some(_) => {
                    mark(&mut s.frames, r.first_frame + i, Frame::Good);
                    good += 1;
                }
                None => {
                    if r.first_frame + i < limit {
                        mark(&mut s.frames, r.first_frame + i, Frame::Lost);
                        lost += 1;
                    }
                }
            }
        }
        let end = (r.first_frame + r.frames.len()).min(limit);
        s.pos = end;
        s.last_t = t;
        s.ended = false;
        let source = match s.sources.iter().position(|x| x == source) {
            Some(i) => i,
            None => {
                s.sources.push(source.to_string());
                s.sources.len() - 1
            }
        };
        s.blocks += 1;
        s.es_sum_db += r.snr_db;
        s.es_max_db = s.es_max_db.max(r.snr_db);
        s.es_min_db = s.es_min_db.min(r.snr_db);
        if s.history.len() == HISTORY_MAX {
            s.history.remove(0);
        }
        s.history.push(Point {
            t,
            source,
            snr_db: r.snr_db,
            carrier_hz: r.freq_hz,
            paths: r.fingers.len(),
            good,
            lost,
        });
        self.dirty.insert(key);
    }

    /// True while the transmission has blocks and no file name: the program then
    /// looks at the front of the file ([`crate::Assembler::front`]).
    pub fn wants_name(&self, call: &str, session: u8) -> bool {
        self.sessions
            .get(&(call.to_string(), session))
            .is_some_and(|s| s.disk_name.is_none())
    }

    /// The front of the file gave its name. `disk_name` is the name the file will
    /// have on disk, and `need` the frames that rebuild it.
    pub fn named(&mut self, call: &str, session: u8, disk_name: &str, need: usize) {
        let key = (call.to_string(), session);
        if let Some(s) = self.sessions.get_mut(&key)
            && !s.saved
        {
            s.disk_name = Some(disk_name.to_string());
            s.need = need;
            self.dirty.insert(key);
        }
    }

    /// The file is on disk as `disk_name`, `bytes` long.
    pub fn saved(&mut self, call: &str, session: u8, disk_name: &str, bytes: usize, need: usize) {
        let key = (call.to_string(), session);
        if let Some(s) = self.sessions.get_mut(&key) {
            s.disk_name = Some(disk_name.to_string());
            s.saved = true;
            s.bytes = bytes;
            s.need = need;
            self.dirty.insert(key);
        }
    }

    /// The station sent its postamble: every transmission of that callsign is over
    /// (a carousel has several, and one postamble after the last).
    pub fn ended(&mut self, call: &str) {
        for (key, s) in &mut self.sessions {
            if s.call == call && !s.ended {
                s.ended = true;
                self.dirty.insert(key.clone());
            }
        }
    }

    /// One row for each transmission that has a file name, oldest first: how well
    /// the broadcast was received, for a list at the end.
    pub fn rows(&self) -> Vec<ReportRow> {
        let mut all: Vec<&Session> = self
            .sessions
            .values()
            .filter(|s| s.disk_name.is_some())
            .collect();
        all.sort_by(|a, b| a.first_t.total_cmp(&b.first_t));
        all.iter()
            .map(|s| ReportRow {
                name: s.disk_name.clone().unwrap_or_default(),
                call: s.call.clone(),
                saved: s.saved,
                ended: s.ended,
                good: s.good(),
                lost: s.lost(),
                rebuilt: s.rebuilt(),
                snr_db: s.es_mean_db() + s.snr_from_es_db,
                snr_max_db: s.es_max_db + s.snr_from_es_db,
                margin_db: s.es_mean_db() + s.ebn0_from_es_db - s.needs_db.0,
            })
            .collect()
    }

    /// [`StatsBook::rows`] as lines of text.
    pub fn report(&self) -> Vec<String> {
        self.rows()
            .iter()
            .map(|r| {
                format!(
                    "{:<28} {:<12} {:>4} good {:>4} lost {:>3} made again, SNR {:>5.1} dB (max {:.1}), margin {:+.1} dB",
                    r.name,
                    if r.saved { "saved" } else { "not complete" },
                    r.good,
                    r.lost,
                    r.rebuilt,
                    r.snr_db,
                    r.snr_max_db,
                    r.margin_db,
                )
            })
            .collect()
    }

    /// The files to write again: name and text of each JavaScript file that has a
    /// transmission which changed since the last call. `written` is the time now,
    /// seconds since 1970 (the page can show how old the numbers are).
    pub fn take_dirty(&mut self, written: u64) -> Vec<(String, String)> {
        let target_of = |s: &Session| s.disk_name.as_deref().and_then(target);
        let files: BTreeSet<String> = std::mem::take(&mut self.dirty)
            .iter()
            .filter_map(|k| self.sessions.get(k))
            .filter_map(target_of)
            .map(|t| t.js)
            .collect();
        files
            .into_iter()
            .map(|js| {
                // Every transmission of this file, by object number. Of two with
                // one number, the newer one counts.
                let mut slots: BTreeMap<usize, &Session> = BTreeMap::new();
                let mut count = 1;
                for s in self.sessions.values() {
                    if let Some(t) = target_of(s).filter(|t| t.js == js) {
                        count = count.max(t.count);
                        let newer = slots.get(&t.index).is_none_or(|o| o.last_t <= s.last_t);
                        if newer {
                            slots.insert(t.index, s);
                        }
                    }
                }
                let mut text = String::new();
                // EasyDRF's objects first, all of them, as its pages expect.
                for i in 0..count {
                    match slots.get(&i) {
                        Some(s) => s.easydrf(i, &mut text),
                        None => {
                            let _ = write!(
                                text,
                                "data{i:02}={{ok:0,SNRav:0.0,SNRmax:0.0,ts:0,gs:0,ps:0}};\r\n"
                            );
                        }
                    }
                }
                for (i, s) in &slots {
                    s.rich(*i, &self.rx, written, &mut text);
                }
                (js, text)
            })
            .collect()
    }
}

/// Writes `text` as `dir/name` in one step: to a temporary file first, then a
/// rename. A page that loads the file each second thus never reads half of it.
pub fn write_js(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, text)?;
    // On Windows, `rename` replaces a file that is there.
    std::fs::rename(&tmp, dir.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use decdsss_core::Profile;
    use decdsss_phy::framing::PayloadType;

    fn header(session: u8, total: u16) -> Header {
        Header {
            profile: Profile::W4000,
            mode: Mode::from_name("ds2-3/4").unwrap(),
            depth: 4,
            ptype: PayloadType::File,
            call: "RNEI".into(),
            session,
            frame0: 0,
            nblocks: 2,
            total_frames: total,
        }
    }

    fn block(first: usize, ok: [bool; 4], snr_db: f64) -> BlockResult {
        BlockResult {
            index: first / 4,
            first_frame: first,
            // Each frame has its number and a count of 6 data frames in front.
            frames: ok
                .iter()
                .enumerate()
                .map(|(i, &g)| {
                    g.then(|| {
                        let mut f = ((first + i) as u16).to_le_bytes().to_vec();
                        f.extend_from_slice(&[6, 0, 1, 2, 3, 4]);
                        f
                    })
                })
                .collect(),
            iterations: vec![1; 4],
            fingers: Vec::new(),
            freq_hz: 1.5,
            snr_db,
        }
    }

    #[test]
    fn names_follow_the_easydrf_rule() {
        let t = |js: &str, index, count| {
            Some(Target {
                js: js.into(),
                index,
                count,
            })
        };
        assert_eq!(target("RNEI31.html"), t("RNEI31.js", 0, 1));
        assert_eq!(target("RNEI31-12345.html.lz"), t("RNEI31-12345.js", 0, 1));
        assert_eq!(target("RCAR-test.htm"), t("RCAR-test.js", 0, 1));
        assert_eq!(target("SWRG-123-07.jpg"), t("SWRG-123.js", 7, 21));
        assert_eq!(
            target("SWRGtest-123-19.png.LZ"),
            t("SWRGtest-123.js", 19, 21)
        );
        // No extension, another name, small letters, an object number too high.
        assert_eq!(target("RNEI31"), None);
        assert_eq!(target("photo.html"), None);
        assert_eq!(target("rnei31.html"), None);
        assert_eq!(target("SWRG-123-30.jpg"), None);
        assert_eq!(target("SWRG"), None);
        assert_eq!(target("é"), None);
    }

    #[test]
    fn a_page_gets_the_easydrf_line_and_the_rich_object() {
        let mut book = StatsBook::new("DecDSSS test");
        let h = header(19, 8);
        book.block(
            5.0,
            "",
            "4 kHz RNEI",
            &h,
            &block(0, [true, true, false, true], 20.0),
        );
        // No name yet: nothing to write.
        assert!(book.wants_name("RNEI", 19));
        assert!(book.take_dirty(0).is_empty());
        book.named("RNEI", 19, "RNEI31.html", 6);
        assert!(!book.wants_name("RNEI", 19));
        let files = book.take_dirty(1000);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "RNEI31.js");
        // In-band SNR of DS2 3/4 on 4 kHz: Es/N0 less 10·log10(2 × 7/8 × 3/4) for
        // Eb/N0, plus the mode's offset. From the mode itself:
        let m = h.mode;
        let snr = 20.0 + m.ebn0_from_es_db(0.0) + m.snr_offset_db(h.profile);
        assert!(files[0].1.starts_with(&format!(
            "data00={{ok:0,SNRav:{snr:.1},SNRmax:{snr:.1},ts:8,gs:3,ps:4}};\r\n"
        )));
        assert!(files[0].1.contains("map:\"ggxg....\""));
        assert!(files[0].1.contains("written:1000"));
        // Nothing changed: nothing to write.
        assert!(book.take_dirty(0).is_empty());

        // The second block, then the file: the lost data frame was made again.
        book.block(7.0, "", "4 kHz RNEI", &h, &block(4, [true; 4], 24.0));
        book.saved("RNEI", 19, "RNEI31.html", 3000, 6);
        book.ended("RNEI");
        let text = &book.take_dirty(0)[0].1;
        assert!(text.contains("data00={ok:1,"));
        assert!(text.contains("ts:8,gs:7,ps:8}"));
        assert!(text.contains("map:\"ggrggggg\""));
        assert!(text.contains("rebuilt:1"));
        assert!(text.contains("ended:true"));
        assert!(text.contains("t:[5.0,7.0]"));
        assert!(text.contains("good:[3,4],lost:[1,0]"));
    }

    #[test]
    fn a_frame_good_on_one_branch_stays_good() {
        let mut book = StatsBook::new("x");
        let h = header(3, 4);
        book.block(
            1.0,
            "usb",
            "3 kHz",
            &h,
            &block(0, [true, false, true, false], 9.0),
        );
        book.block(
            1.0,
            "lsb",
            "3 kHz",
            &h,
            &block(0, [false, true, true, false], 7.0),
        );
        book.named("RNEI", 3, "RNEI01.html", 3);
        let text = &book.take_dirty(0)[0].1;
        assert!(text.contains("map:\"gggx\""));
        assert!(text.contains("sources:[\"usb\",\"lsb\"]"));
        assert!(text.contains("src:[0,1]"));
    }

    #[test]
    fn the_fill_of_a_short_block_is_not_a_frame() {
        let mut book = StatsBook::new("x");
        // A pass of 6 frames at depth 4: the second block has two zero frames.
        let h = header(4, 12);
        book.block(1.0, "", "3 kHz", &h, &block(0, [true; 4], 9.0));
        let mut short = block(4, [true, true, false, false], 9.0);
        short.frames[2] = Some(vec![0u8; 8]);
        short.frames[3] = Some(vec![0u8; 8]);
        book.block(2.0, "", "3 kHz", &h, &short);
        book.named("RNEI", 4, "RNEI01.html", 6);
        let text = &book.take_dirty(0)[0].1;
        assert!(text.contains("ts:12,gs:6,ps:8}"), "{text}");
        assert!(text.contains("map:\"gggggg......\""), "{text}");
        // The last block of the transmission does not go past the header's count.
        let mut last = block(8, [true; 4], 9.0);
        last.first_frame = 10;
        book.block(3.0, "", "3 kHz", &h, &last);
        let text = &book.take_dirty(0)[0].1;
        assert!(text.contains("ts:12,"), "{text}");
    }

    #[test]
    fn a_swrg_set_has_all_its_objects() {
        let mut book = StatsBook::new("x");
        book.block(1.0, "", "3 kHz", &header(1, 4), &block(0, [true; 4], 9.0));
        book.block(9.0, "", "3 kHz", &header(2, 4), &block(0, [true; 4], 9.0));
        book.saved("RNEI", 1, "SWRG-123-00.jpg", 10, 3);
        book.saved("RNEI", 2, "SWRG-123-02.jpg", 10, 3);
        let files = book.take_dirty(0);
        assert_eq!(files.len(), 1);
        let (js, text) = &files[0];
        assert_eq!(js, "SWRG-123.js");
        assert_eq!(text.matches("\r\ndata").count() + 1, 21);
        assert!(text.contains("data00={ok:1,"));
        assert!(text.contains("data01={ok:0,"));
        assert!(text.contains("data02={ok:1,"));
        assert!(text.contains("decdsss02={"));
        assert!(!text.contains("decdsss01={"));
    }

    #[test]
    fn text_from_the_air_cannot_leave_its_string() {
        assert_eq!(js_string("RNEI-1.html"), "\"RNEI-1.html\"");
        assert_eq!(
            js_string("a\";alert(1)//<\\"),
            "\"a\\u0022\\u003balert(1)//\\u003c\\u005c\""
        );
        assert_eq!(js_string("😀"), "\"\\ud83d\\ude00\"");
    }
}
