// made by CasualArclamp
//! A carousel: several files in one transmission, for a radiogram page and its
//! pictures. Each file is a transmission of its own (the next session number),
//! and the passes go in turn: pass 1 of every file, then pass 2 of every file.
//! Each later pass has new coded frames, so a listener who lost a part of a file
//! gets what is missing in the next round.
//!
//! [`Bundle`] is the `.rnei` file: the files and the transmit settings in one file
//! that a person makes once (`decdsss pack`) and the transmit side loads.

use crate::compress::Method;
use crate::container;
use crate::send::{SendSpec, Timeline, plan_passes, timeline};
use decdsss_core::{Mode, Profile};
use decdsss_fec::crc::crc32;
use decdsss_phy::codes::normalise_call;
use decdsss_phy::framing::DEPTHS;
use decdsss_phy::tx::Segment;

/// Files in a carousel at most: each needs a session number (6 bits).
pub const MAX_FILES: usize = 64;

/// One file of a carousel as it will be sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// Bytes of the file.
    pub bytes: usize,
    /// Bytes of its container, and how it was compressed (if it was).
    pub packed: usize,
    pub method: Option<Method>,
    pub session: u8,
    pub data_frames: usize,
    /// Frames in each pass.
    pub per_pass: usize,
}

/// A carousel that is ready to send.
#[derive(Clone, Debug)]
pub struct Carousel {
    /// Every segment in the order it goes out.
    pub segments: Vec<Segment>,
    pub files: Vec<Entry>,
    pub passes: usize,
}

/// A file in its container, compressed when that is shorter. A carousel sends
/// every file as it is (no picture is scaled), so a page finds it by its name.
pub fn pack(name: &str, data: &[u8]) -> (Vec<u8>, Option<Method>) {
    container::pack_auto(name, data)
}

/// Plans a carousel of `files` (name and bytes). `spec` gives the settings for
/// all of them: its `session` is that of the first file, and its `passes` the
/// number of rounds.
pub fn plan_carousel(spec: &SendSpec, files: &[(String, Vec<u8>)]) -> Result<Carousel, String> {
    if files.is_empty() {
        return Err("a carousel needs a file".into());
    }
    if files.len() > MAX_FILES {
        return Err(format!("a carousel has {MAX_FILES} files at most"));
    }
    let passes = spec.passes.max(1);
    let mut entries = Vec::new();
    let mut by_file = Vec::new();
    for (i, (name, data)) in files.iter().enumerate() {
        let one = SendSpec {
            session: (spec.session + i as u8) & 63,
            passes,
            ..spec.clone()
        };
        let (stream, method) = pack(name, data);
        let (plan, pass_segs) = plan_passes(&one, &stream).map_err(|e| format!("{name}: {e}"))?;
        entries.push(Entry {
            name: name.clone(),
            bytes: data.len(),
            packed: stream.len(),
            method,
            session: one.session,
            data_frames: plan.data_frames,
            per_pass: plan.frames() / passes,
        });
        by_file.push(pass_segs);
    }
    let mut segments = Vec::new();
    for pass in 0..passes {
        for f in &by_file {
            segments.extend(f.get(pass).cloned().unwrap_or_default());
        }
    }
    Ok(Carousel {
        segments,
        files: entries,
        passes,
    })
}

/// The [`Timeline`] of a carousel whose containers have the lengths
/// `packed_lens`, without the work of making the frames: for a preview.
pub fn carousel_timeline(spec: &SendSpec, packed_lens: &[usize]) -> Result<Timeline, String> {
    let passes = spec.passes.max(1);
    let one = SendSpec {
        passes,
        ..spec.clone()
    };
    let each: Vec<Timeline> = packed_lens
        .iter()
        .map(|&n| timeline(&one, n))
        .collect::<Result<_, _>>()?;
    let first = each.first().ok_or("a carousel needs a file")?;
    // Blocks in a segment at most, as `send::cut_segments` cuts them.
    let per_segment = ((spec.resync_s / first.block_s).floor() as usize).clamp(1, 4095);
    let mut segments = Vec::new();
    for _ in 0..passes {
        for t in &each {
            let mut blocks = t.per_pass.div_ceil(t.depth);
            while blocks > 0 {
                let n = blocks.min(per_segment);
                segments.push(n);
                blocks -= n;
            }
        }
    }
    Ok(Timeline {
        lead_s: first.lead_s,
        block_s: first.block_s,
        depth: first.depth,
        segments,
        data_frames: each.iter().map(|t| t.data_frames).sum(),
        frames: each.iter().map(|t| t.frames).sum(),
        per_pass: each.iter().map(|t| t.per_pass).sum(),
        eot_s: first.eot_s,
    })
}

/// Seconds that one pass of one file takes in a carousel: its segments with
/// their preambles and headers, for a container of `packed_len` bytes. The end
/// mark of the transmission is not in it.
pub fn pass_seconds(spec: &SendSpec, packed_len: usize) -> Result<f64, String> {
    let t = timeline(
        &SendSpec {
            passes: 1,
            ..spec.clone()
        },
        packed_len,
    )?;
    let per_segment = ((spec.resync_s / t.block_s).floor() as usize).clamp(1, 4095);
    let blocks = t.per_pass.div_ceil(t.depth);
    Ok(blocks as f64 * t.block_s + blocks.div_ceil(per_segment) as f64 * t.lead_s)
}

/// The files beside `page` that the page names, in the order it names them: its
/// pictures. The statistics files that a receiver wrote there (`.js`) are left
/// out.
pub fn pictures_of(page: &std::path::Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    let folder = page
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let name = page
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let text = std::fs::read(page)?;
    let beside: Vec<String> = std::fs::read_dir(folder)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    Ok(named_in_page(&name, &text, &beside)
        .into_iter()
        .filter(|n| !n.to_ascii_lowercase().ends_with(".js"))
        .map(|n| folder.join(n))
        .collect())
}

/// The start value of the reception statistics, as a radiogram page has it in
/// its first script (EasyDRF and DecDSSS write the same object to `NAME.js`).
const FIRST_STATS: &[u8] =
    b"<script id=snr>data00={ok:0,SNRav:0,SNRmax:0,ts:0,gs:0,ps:0};</script>";

/// Repairs a radiogram page that was saved from a browser ("Save page as").
///
/// A radiogram page starts with a script that gives `data00` its first value.
/// The page then puts a script that loads `NAME.js` in the place of that one, so
/// the copy that a browser saves has no first value. Its script then stops with
/// an error at the first read of `data00`, and nothing on the page moves.
///
/// Returns the page with the first value put back (after the doctype), and
/// without the script tag that the browser saved in its place. `None` if the
/// page does not read `data00`, or gives it a value itself.
pub fn repair_page(page: &[u8]) -> Option<Vec<u8>> {
    let has = |what: &[u8]| page.windows(what.len()).any(|w| w == what);
    if !has(b"data00.") || has(b"data00=") || has(b"data00 =") {
        return None;
    }
    // After the doctype, so the browser does not go to its quirks mode.
    let lower: Vec<u8> = page.iter().take(64).map(u8::to_ascii_lowercase).collect();
    let at = if lower.starts_with(b"<!doctype") {
        page.iter().position(|&b| b == b'>').map_or(0, |i| i + 1)
    } else {
        0
    };
    let mut out = page[..at].to_vec();
    out.extend_from_slice(FIRST_STATS);
    // The tag the browser saved: <script id="snr" src="OLDNAME.js?v=..."></script>.
    let rest = &page[at..];
    const OPEN: &[u8] = b"<script id=\"snr\" src=\"";
    const CLOSE: &[u8] = b"</script>";
    let stale = rest
        .windows(OPEN.len())
        .position(|w| w == OPEN)
        .and_then(|a| {
            let end = rest[a..].windows(CLOSE.len()).position(|w| w == CLOSE)?;
            // Only a tag with nothing in it (a short one) is that tag.
            (end < 300).then_some((a, a + end + CLOSE.len()))
        });
    match stale {
        Some((a, b)) => {
            out.extend_from_slice(&rest[..a]);
            out.extend_from_slice(&rest[b..]);
        }
        None => out.extend_from_slice(rest),
    }
    Some(out)
}

/// The first line of a version 2 `.rnei` file. DecDSSS and DecHAMDRM share
/// this format; the `modem` line tells which program sends the file.
const MAGIC: &str = "RNEI 2";
/// The first line of a version 1 file (DecDSSS only, before 2026-12-14).
const MAGIC_V1: &str = "DECDSSS-RNEI 1";
/// The value of the `modem` line for this program.
pub const MODEM: &str = "decdsss";

/// The message for a `.rnei` file of a different modem.
fn for_other_modem(modem: &str) -> String {
    match modem {
        "hamdrm" => "this .rnei file is for DecHAMDRM, not DecDSSS: open it in DecHAMDRM, \
                     or make a new one for DecDSSS"
            .into(),
        "" => "the .rnei file does not say its modem".into(),
        m => format!("this .rnei file is for the modem {m:?}, not DecDSSS"),
    }
}

/// A `.rnei` file: the files of a carousel and the settings to send them with.
///
/// The file is text lines, an empty line, then the bytes of the files one after
/// the other:
///
/// ```text
/// RNEI 2
/// modem=decdsss
/// call=RNEI
/// profile=4k
/// mode=ds2-3/4
/// depth=4
/// repeat=2
/// parity=25
/// resync=60
/// wfid=0
/// file=6227 1a2b3c4d RNEI31.html
/// file=8777 99aabbcc RNEI31-1.jpg
///
/// (6227 bytes, then 8777 bytes)
/// ```
///
/// A `file` line has the length, the CRC-32 (hexadecimal) and the name. A line
/// with a key this version does not know is ignored. Version 1 files
/// (`DECDSSS-RNEI 1`, no `modem` line) are read too.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    pub call: String,
    pub profile: Profile,
    pub mode: Mode,
    pub depth: usize,
    /// Passes (rounds of the carousel).
    pub repeat: usize,
    /// Coded frames, percent of the data frames.
    pub parity: f64,
    /// Seconds of payload between preambles.
    pub resync: f64,
    /// Write the callsign and mode on the waterfall first.
    pub wfid: bool,
    /// Name and bytes of each file, the page first.
    pub files: Vec<(String, Vec<u8>)>,
}

impl Bundle {
    /// True if `bytes` start as a `.rnei` file of either modem does.
    pub fn is_bundle(bytes: &[u8]) -> bool {
        bytes.starts_with(MAGIC.as_bytes()) || bytes.starts_with(MAGIC_V1.as_bytes())
    }

    /// Checks the settings, as the transmitter will.
    pub fn check(&self) -> Result<(), String> {
        if normalise_call(&self.call).is_none() {
            return Err(format!(
                "{:?} is not a callsign this modem can send (A-Z, 0-9 and /, up to 9)",
                self.call
            ));
        }
        if !DEPTHS.contains(&self.depth) {
            return Err("depth must be 1, 2, 4 or 8".into());
        }
        if self.files.is_empty() || self.files.len() > MAX_FILES {
            return Err(format!("a .rnei file has 1 to {MAX_FILES} files"));
        }
        for (name, _) in &self.files {
            if name.is_empty() || name.len() > 200 || name.contains(['\n', '\r', '/', '\\']) {
                return Err(format!("{name:?} is not a file name a .rnei file can hold"));
            }
        }
        Ok(())
    }

    /// The bytes of the `.rnei` file.
    pub fn write(&self) -> Vec<u8> {
        let mut head = format!(
            "{MAGIC}\nmodem={MODEM}\ncall={}\nprofile={}\nmode={}\ndepth={}\nrepeat={}\nparity={}\nresync={}\nwfid={}\n",
            self.call,
            self.profile.name(),
            self.mode.name(),
            self.depth,
            self.repeat,
            self.parity,
            self.resync,
            u8::from(self.wfid),
        );
        for (name, data) in &self.files {
            head.push_str(&format!("file={} {:08x} {name}\n", data.len(), crc32(data)));
        }
        head.push('\n');
        let mut out = head.into_bytes();
        for (_, data) in &self.files {
            out.extend_from_slice(data);
        }
        out
    }

    /// Reads a `.rnei` file. An error says what is wrong with it.
    pub fn read(bytes: &[u8]) -> Result<Bundle, String> {
        if !Bundle::is_bundle(bytes) {
            return Err("not a .rnei file (or a newer version of one)".into());
        }
        // The header ends at the first empty line.
        let end = bytes
            .windows(2)
            .position(|w| w == b"\n\n")
            .ok_or("the .rnei file has no end of its header")?;
        let head = std::str::from_utf8(&bytes[..end]).map_err(|_| "the header is not text")?;
        if bytes.starts_with(MAGIC.as_bytes()) {
            let modem = head
                .lines()
                .find_map(|l| l.strip_prefix("modem="))
                .unwrap_or("");
            if modem != MODEM {
                return Err(for_other_modem(modem));
            }
        }
        let mut b = Bundle {
            call: String::new(),
            profile: Profile::W4000,
            mode: Mode::from_name("ds2-3/4").expect("the mode exists"),
            depth: 4,
            repeat: 1,
            parity: 25.0,
            resync: 60.0,
            wfid: false,
            files: Vec::new(),
        };
        let mut body = &bytes[end + 2..];
        for line in head.lines().skip(1) {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let bad = || format!("the .rnei file has a bad line: {line:?}");
            match key {
                "call" => b.call = value.to_string(),
                "profile" => b.profile = Profile::from_name(value).ok_or_else(bad)?,
                "mode" => b.mode = Mode::from_name(value).ok_or_else(bad)?,
                "depth" => b.depth = value.parse().map_err(|_| bad())?,
                "repeat" => b.repeat = value.parse::<usize>().map_err(|_| bad())?.clamp(1, 16),
                "parity" => b.parity = value.parse::<f64>().map_err(|_| bad())?.clamp(0.0, 400.0),
                "resync" => b.resync = value.parse::<f64>().map_err(|_| bad())?.clamp(1.0, 3600.0),
                "wfid" => b.wfid = value == "1",
                "file" => {
                    let mut parts = value.splitn(3, ' ');
                    let len: usize = parts.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
                    let crc = parts
                        .next()
                        .and_then(|v| u32::from_str_radix(v, 16).ok())
                        .ok_or_else(bad)?;
                    let name = parts.next().ok_or_else(bad)?;
                    if body.len() < len {
                        return Err(format!("the .rnei file is cut short in {name}"));
                    }
                    let (data, rest) = body.split_at(len);
                    if crc32(data) != crc {
                        return Err(format!("the .rnei file is damaged in {name}"));
                    }
                    b.files.push((name.to_string(), data.to_vec()));
                    body = rest;
                }
                _ => {}
            }
        }
        b.check()?;
        Ok(b)
    }

    /// The transmit settings as a [`SendSpec`], for `session` as the first file's.
    pub fn spec(&self, session: u8) -> Result<SendSpec, String> {
        Ok(SendSpec {
            profile: self.profile,
            mode: self.mode,
            depth: self.depth,
            call: normalise_call(&self.call).ok_or("the callsign is not valid")?,
            session: session & 63,
            ptype: decdsss_phy::framing::PayloadType::File,
            resync_s: self.resync,
            parity: self.parity / 100.0,
            passes: self.repeat.max(1),
        })
    }
}

/// The names of files in `folder` that the text of `page` names, in the order
/// the page names them: the pictures of a radiogram page. `folder` is the list
/// of file names beside the page; the page itself is left out.
pub fn named_in_page(page_name: &str, page: &[u8], folder: &[String]) -> Vec<String> {
    let text = String::from_utf8_lossy(page);
    let mut found: Vec<(usize, &String)> = folder
        .iter()
        .filter(|n| n.as_str() != page_name && n.contains('.'))
        .filter_map(|n| text.find(n.as_str()).map(|at| (at, n)))
        .collect();
    found.sort();
    found.into_iter().map(|(_, n)| n.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use decdsss_phy::framing::PayloadType;

    fn spec(passes: usize) -> SendSpec {
        SendSpec {
            profile: Profile::W4000,
            mode: Mode::from_name("ds2-3/4").unwrap(),
            depth: 4,
            call: "RNEI".into(),
            session: 62,
            ptype: PayloadType::File,
            resync_s: 20.0,
            parity: 0.25,
            passes,
        }
    }

    fn files() -> Vec<(String, Vec<u8>)> {
        vec![
            ("RNEI01.html".into(), b"<p>RNEI01-1.jpg</p>".repeat(90)),
            (
                "RNEI01-1.jpg".into(),
                (0..5000u32).map(|i| (i * 131 % 251) as u8).collect(),
            ),
            (
                "RNEI01-2.jpg".into(),
                (0..9000u32).map(|i| (i * 17 % 253) as u8).collect(),
            ),
        ]
    }

    #[test]
    fn passes_go_in_turn_and_sessions_follow_on() {
        let c = plan_carousel(&spec(2), &files()).unwrap();
        assert_eq!(
            c.files.iter().map(|f| f.session).collect::<Vec<_>>(),
            [62, 63, 0]
        );
        // The sessions of the segments: every file once, then every file again.
        let mut order: Vec<u8> = c.segments.iter().map(|s| s.header.session).collect();
        order.dedup();
        assert_eq!(order, [62, 63, 0, 62, 63, 0]);
        // The second round starts each file at its second pass.
        let second = c
            .segments
            .iter()
            .rposition(|s| s.header.session == 62)
            .unwrap();
        let start = c.segments[..=second]
            .iter()
            .rev()
            .take_while(|s| s.header.session == 62)
            .last()
            .unwrap();
        assert_eq!(usize::from(start.header.frame0), c.files[0].per_pass);
    }

    #[test]
    fn the_preview_timeline_is_that_of_the_segments() {
        for passes in [1, 3] {
            let sp = spec(passes);
            let c = plan_carousel(&sp, &files()).unwrap();
            let lens: Vec<usize> = c.files.iter().map(|f| f.packed).collect();
            let t = carousel_timeline(&sp, &lens).unwrap();
            let blocks: Vec<usize> = c
                .segments
                .iter()
                .map(|s| usize::from(s.header.nblocks))
                .collect();
            assert_eq!(t.segments, blocks);
            let made = Timeline::of_segments(&c.segments).unwrap();
            assert!((t.seconds() - made.seconds()).abs() < 1e-9);
            // The parts of the timeline bar add up to the whole.
            let parts: f64 = lens.iter().map(|&n| pass_seconds(&sp, n).unwrap()).sum();
            assert!((parts * passes as f64 + t.eot_s - t.seconds()).abs() < 1e-6);
        }
    }

    #[test]
    fn a_bundle_comes_back_as_it_went() {
        let b = Bundle {
            call: "RNEI".into(),
            profile: Profile::W4000,
            mode: Mode::from_name("ds2-3/4").unwrap(),
            depth: 4,
            repeat: 2,
            parity: 25.0,
            resync: 60.0,
            wfid: true,
            files: files(),
        };
        let bytes = b.write();
        assert!(Bundle::is_bundle(&bytes));
        assert_eq!(Bundle::read(&bytes).unwrap(), b);
        // Damage, a short file, another file.
        let mut bad = bytes.clone();
        let n = bad.len();
        bad[n - 5] ^= 1;
        assert!(Bundle::read(&bad).unwrap_err().contains("damaged"));
        assert!(
            Bundle::read(&bytes[..n - 10])
                .unwrap_err()
                .contains("cut short")
        );
        assert!(Bundle::read(b"<html>").is_err());
        // A key of a later version is ignored.
        let text = String::from_utf8_lossy(&bytes).replacen("call=", "later=1\ncall=", 1);
        assert!(text.contains("later=1"));
        // Version 2 says its modem. A version 1 file still reads.
        assert!(bytes.starts_with(b"RNEI 2\nmodem=decdsss\n"));
        let head = b"RNEI 2\nmodem=decdsss\n".len();
        let v1 = [b"DECDSSS-RNEI 1\n".as_slice(), &bytes[head..]].concat();
        assert_eq!(Bundle::read(&v1).unwrap(), b);
        // A DecHAMDRM file is refused with a message that names it.
        let hamdrm = [b"RNEI 2\nmodem=hamdrm\n".as_slice(), &bytes[head..]].concat();
        assert!(Bundle::is_bundle(&hamdrm));
        assert!(Bundle::read(&hamdrm).unwrap_err().contains("DecHAMDRM"));
    }

    #[test]
    fn a_bundle_refuses_bad_settings() {
        let mut b = Bundle {
            call: "RNEI".into(),
            profile: Profile::W4000,
            mode: Mode::from_name("ds2-3/4").unwrap(),
            depth: 4,
            repeat: 1,
            parity: 25.0,
            resync: 60.0,
            wfid: false,
            files: files(),
        };
        assert!(b.check().is_ok());
        b.call = "not a call".into();
        assert!(b.check().is_err());
        b.call = "RNEI".into();
        b.files[0].0 = "a/b.html".into();
        assert!(b.check().is_err());
    }

    #[test]
    fn a_page_saved_from_a_browser_gets_its_first_value_back() {
        let saved = b"<!DOCTYPE html>\n<html><script>var p=data00.gs;</script>\
            <script id=\"snr\" src=\"RNEI-RRR31.js?v=1796814650095\"></script></body></html>";
        let fixed = repair_page(saved).unwrap();
        let text = String::from_utf8(fixed.clone()).unwrap();
        assert!(text.starts_with("<!DOCTYPE html><script id=snr>data00={ok:0,"));
        assert!(!text.contains("RNEI-RRR31.js"));
        assert!(text.ends_with("</script></body></html>"));
        // A page that is in order, and a page with no statistics, stay as they are.
        assert_eq!(repair_page(&fixed), None);
        assert_eq!(repair_page(b"<html><p>no numbers</p></html>"), None);
    }

    #[test]
    fn the_pictures_of_a_page_are_found_by_name() {
        let folder: Vec<String> = ["b.jpg", "page.html", "a.jpg", "other.png", "notes"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let page = br#"<img src="a.jpg"> var PICS=["b.jpg"]; notes"#;
        assert_eq!(
            named_in_page("page.html", page, &folder),
            ["a.jpg", "b.jpg"]
        );
    }
}
