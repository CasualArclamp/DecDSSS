// made by CasualArclamp
//! Receive-side assembly: erasure-coded frames from any segment and any pass,
//! into files.

use crate::container;
use crate::erasure::Decoder;
use crate::live::LiveDecoder;
use crate::send::FRAME_META;
use crate::voice;
use decdsss_codec2::Mode as Codec;
use decdsss_phy::framing::{Header, PayloadType};
use decdsss_phy::rx::payload::BlockResult;
use std::collections::BTreeMap;

/// A file that arrived whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedFile {
    pub call: String,
    pub session: u8,
    pub ptype: PayloadType,
    pub name: String,
    pub data: Vec<u8>,
}

/// How far a transmission has got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Distinct frames in (data or coded: any `need` of them suffice).
    pub have: usize,
    /// Frames needed to rebuild the file.
    pub need: usize,
    /// Which data frames are held as themselves.
    pub data_held: Vec<bool>,
    pub ptype: PayloadType,
}

/// The front of a file that has not all arrived: what its first frames carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Front {
    pub name: String,
    /// The file's bytes so far, from the first, with no gap.
    pub data: Vec<u8>,
    /// The file's length once complete.
    pub total: usize,
}

struct Transfer {
    decoder: Decoder,
    done: bool,
    ptype: PayloadType,
}

/// A speech transmission that has arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedVoice {
    pub call: String,
    pub session: u8,
    pub codec: Codec,
    /// 8 kHz mono speech; the frames that never came are silence.
    pub speech: Vec<i16>,
    /// Frames of the transmission that never came.
    pub lost: usize,
}

/// How far a speech transmission has got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceProgress {
    pub codec: Codec,
    pub have: usize,
    pub total: usize,
    /// Which frames are in, by frame number.
    pub map: Vec<bool>,
}

struct VoiceTransfer {
    codec: Codec,
    total: usize,
    /// Data of each frame that has arrived, by frame number.
    frames: BTreeMap<usize, Vec<u8>>,
    done: bool,
}

/// Speech of a live transmission, as it comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveChunk {
    pub call: String,
    pub session: u8,
    pub codec: Codec,
    /// 8 kHz speech to play next, silence for frames that were lost.
    pub pcm: Vec<i16>,
    /// Speech frames lost just before this chunk.
    pub lost: usize,
    /// The talker let go: this is the last chunk (it may be empty).
    pub ended: bool,
}

/// A live transmission being received.
struct LiveTransfer {
    decoder: LiveDecoder,
    codec: Codec,
    /// All the speech so far (for the saved file and the display).
    speech: Vec<i16>,
    lost: usize,
    done: bool,
}

/// Gathers frames by (callsign, session).
#[derive(Default)]
pub struct Assembler {
    transfers: BTreeMap<(String, u8), Transfer>,
    voices: BTreeMap<(String, u8), VoiceTransfer>,
    lives: BTreeMap<(String, u8), LiveTransfer>,
    live_chunks: Vec<LiveChunk>,
    finished_voice: Vec<ReceivedVoice>,
}

impl Assembler {
    pub fn new() -> Assembler {
        Assembler::default()
    }

    /// Takes a decoded block; returns the file if this block completed it. A
    /// speech transmission is gathered too, and handed over by
    /// [`Assembler::take_voice`] when it is whole.
    pub fn push(&mut self, header: &Header, block: &BlockResult) -> Option<ReceivedFile> {
        if let Some(codec) = voice::codec_of(header.ptype) {
            self.push_voice(header, block, codec);
            return None;
        }
        let key = (header.call.clone(), header.session);
        let mut finished = None;
        for data in block.frames.iter().flatten() {
            if data.len() < FRAME_META + 2 {
                continue;
            }
            let ident = u16::from_le_bytes([data[0], data[1]]);
            let count = usize::from(u16::from_le_bytes([data[2], data[3]]));
            let shard = &data[FRAME_META..];
            if count == 0 || !shard.len().is_multiple_of(2) {
                continue;
            }
            // A different message under the same call and session starts over.
            let fresh = match self.transfers.get(&key) {
                Some(t) => t.decoder.count() != count || t.decoder.block_bytes() != shard.len(),
                None => true,
            };
            if fresh {
                self.transfers.insert(
                    key.clone(),
                    Transfer {
                        decoder: Decoder::new(count, shard.len()),
                        done: false,
                        ptype: header.ptype,
                    },
                );
            }
            let t = self.transfers.get_mut(&key)?;
            if t.done || !t.decoder.push(ident, shard) {
                continue;
            }
            if t.decoder.have() < t.decoder.count() {
                continue;
            }
            let Some(bytes) = t.decoder.solve() else {
                continue;
            };
            match container::unpack(&bytes) {
                Some((name, file)) => {
                    t.done = true;
                    finished = Some(ReceivedFile {
                        call: header.call.clone(),
                        session: header.session,
                        ptype: t.ptype,
                        name,
                        data: file,
                    });
                }
                None => {
                    // Frames of two different files mixed (a session number reused
                    // while the last file was incomplete): forget what is held and
                    // start again. The new file then needs another pass.
                    self.transfers.remove(&key);
                }
            }
        }
        finished
    }

    /// A live transmission (a header with no frame total): its frames go to a
    /// decoder in the order they come, and the speech out as chunks.
    fn push_live(&mut self, header: &Header, block: &BlockResult, codec: Codec) {
        let key = (header.call.clone(), header.session);
        let Some(decoder) = LiveDecoder::new(codec) else {
            return;
        };
        let live = self
            .lives
            .entry(key.clone())
            .or_insert_with(|| LiveTransfer {
                decoder,
                codec,
                speech: Vec::new(),
                lost: 0,
                done: false,
            });
        if live.done {
            return;
        }
        for data in block.frames.iter().flatten() {
            let played = live.decoder.push(data);
            if played.pcm.is_empty() && !played.ended {
                continue;
            }
            live.speech.extend_from_slice(&played.pcm);
            live.lost += played.lost;
            self.live_chunks.push(LiveChunk {
                call: key.0.clone(),
                session: key.1,
                codec,
                pcm: played.pcm,
                lost: played.lost,
                ended: played.ended,
            });
            if played.ended {
                live.done = true;
                self.finished_voice.push(ReceivedVoice {
                    call: key.0.clone(),
                    session: key.1,
                    codec,
                    speech: live.speech.clone(),
                    lost: live.lost,
                });
                break;
            }
        }
    }

    /// Speech of live transmissions that has come since the last call, in order.
    pub fn take_live(&mut self) -> Vec<LiveChunk> {
        std::mem::take(&mut self.live_chunks)
    }

    /// The receiver heard the postamble of a live transmission whose end frame was
    /// lost (or never decoded): close it as the end frame would have. Does nothing
    /// if it has ended already or was never heard.
    pub fn end_live(&mut self, call: &str, session: u8) {
        let key = (call.to_string(), session);
        let Some(live) = self.lives.get_mut(&key) else {
            return;
        };
        if live.done {
            return;
        }
        live.done = true;
        let codec = live.codec;
        self.live_chunks.push(LiveChunk {
            call: key.0.clone(),
            session: key.1,
            codec,
            pcm: Vec::new(),
            lost: 0,
            ended: true,
        });
        self.finished_voice.push(ReceivedVoice {
            call: key.0,
            session: key.1,
            codec,
            speech: live.speech.clone(),
            lost: live.lost,
        });
    }

    /// All the speech of a live transmission so far, and whether it has ended.
    pub fn live_speech(&self, call: &str, session: u8) -> Option<(&[i16], bool)> {
        let l = self.lives.get(&(call.to_string(), session))?;
        Some((&l.speech, l.done))
    }

    fn push_voice(&mut self, header: &Header, block: &BlockResult, codec: Codec) {
        if header.total_frames == 0 {
            return self.push_live(header, block, codec);
        }
        let key = (header.call.clone(), header.session);
        let total = usize::from(header.total_frames);
        // A different transmission under the same call and session starts over.
        if self
            .voices
            .get(&key)
            .is_some_and(|v| v.total != total || v.codec != codec)
        {
            self.voices.remove(&key);
        }
        let v = self
            .voices
            .entry(key.clone())
            .or_insert_with(|| VoiceTransfer {
                codec,
                total,
                frames: BTreeMap::new(),
                done: false,
            });
        for (k, f) in block.frames.iter().enumerate() {
            let at = block.first_frame + k;
            if let Some(data) = f
                && at < total
            {
                v.frames.entry(at).or_insert_with(|| data.clone());
            }
        }
        if !v.done && v.frames.len() == total {
            v.done = true;
            let (speech, lost) = Self::render(v);
            self.finished_voice.push(ReceivedVoice {
                call: key.0,
                session: key.1,
                codec,
                speech,
                lost,
            });
        }
    }

    fn render(v: &VoiceTransfer) -> (Vec<i16>, usize) {
        let frames: Vec<Option<&[u8]>> = (0..v.total)
            .map(|i| v.frames.get(&i).map(Vec::as_slice))
            .collect();
        voice::render_speech(v.codec, &frames)
    }

    /// Speech transmissions that have become whole since the last call.
    pub fn take_voice(&mut self) -> Vec<ReceivedVoice> {
        std::mem::take(&mut self.finished_voice)
    }

    /// Progress of a speech transmission, if any frame of it has arrived.
    pub fn voice_progress(&self, call: &str, session: u8) -> Option<VoiceProgress> {
        let v = self.voices.get(&(call.to_string(), session))?;
        Some(VoiceProgress {
            codec: v.codec,
            have: v.frames.len(),
            total: v.total,
            map: (0..v.total).map(|i| v.frames.contains_key(&i)).collect(),
        })
    }

    /// The speech of a transmission so far, with silence for the frames that
    /// have not arrived (and for those after the last one that has), and how
    /// many frames are missing.
    pub fn voice_speech(&self, call: &str, session: u8) -> Option<(Vec<i16>, usize)> {
        let v = self.voices.get(&(call.to_string(), session))?;
        Some(Self::render(v))
    }

    /// Progress of a transmission, if any frame of it has arrived.
    pub fn progress(&self, call: &str, session: u8) -> Option<Progress> {
        self.transfers
            .get(&(call.to_string(), session))
            .map(|t| Progress {
                have: t.decoder.have().min(t.decoder.count()),
                need: t.decoder.count(),
                data_held: t.decoder.data_held(),
                ptype: t.ptype,
            })
    }

    /// The front of a transmission's file that has arrived without a gap, if the
    /// container's name and length are in: enough for a picture to be drawn
    /// as far as it goes. The data frames come first in a pass, so the front
    /// grows as they arrive.
    pub fn front(&self, call: &str, session: u8) -> Option<Front> {
        let t = self.transfers.get(&(call.to_string(), session))?;
        let prefix = t.decoder.prefix();
        let (name, data, total) = container::peek(&prefix)?;
        Some(Front {
            name,
            data: data.to_vec(),
            total,
        })
    }

    /// The name of a transmission's file, once its first data frame is in. Unlike
    /// [`Assembler::front`], this works for a compressed file too.
    pub fn name(&self, call: &str, session: u8) -> Option<String> {
        let t = self.transfers.get(&(call.to_string(), session))?;
        container::name(&t.decoder.prefix())
    }

    /// True once the file of a transmission has been delivered.
    pub fn is_done(&self, call: &str, session: u8) -> bool {
        self.transfers
            .get(&(call.to_string(), session))
            .is_some_and(|t| t.done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::send::{SendSpec, plan};
    use decdsss_core::{Mode, Profile};
    use decdsss_phy::framing::PayloadType;

    fn block(frames: Vec<Option<Vec<u8>>>) -> BlockResult {
        BlockResult {
            index: 0,
            first_frame: 0,
            frames,
            iterations: vec![],
            fingers: vec![],
            freq_hz: 0.0,
            snr_db: 0.0,
        }
    }

    fn spec(parity: f64, passes: usize) -> SendSpec {
        SendSpec {
            profile: Profile::W2400,
            mode: Mode::from_name("ds8-1/2").unwrap(),
            depth: 1,
            call: "VK2ABC".into(),
            session: 9,
            ptype: PayloadType::File,
            resync_s: 20.0,
            parity,
            passes,
        }
    }

    fn frames_of(p: &crate::send::Plan) -> Vec<Vec<u8>> {
        p.segments.iter().flat_map(|s| s.frames.clone()).collect()
    }

    #[test]
    fn a_file_arrives_with_a_third_of_the_frames_lost() {
        let data: Vec<u8> = (0..2000u32).map(|i| (i * 13) as u8).collect();
        let stream = container::pack("a.bin", &data);
        let p = plan(&spec(0.5, 1), &stream).unwrap();
        let all = frames_of(&p);
        let header = &p.segments[0].header;
        let mut asm = Assembler::new();
        let mut done = None;
        // Every third frame is lost, data and coded alike.
        for (i, f) in all.iter().enumerate() {
            let got = (i % 3 != 1).then(|| f.clone());
            done = done.or(asm.push(header, &block(vec![got])));
        }
        let file = done.expect("a half-again of parity covers a third lost");
        assert_eq!(
            (file.name.as_str(), file.data.as_slice()),
            ("a.bin", &data[..])
        );
        assert!(asm.is_done("VK2ABC", 9));
        // And it is delivered only once.
        assert!(
            asm.push(header, &block(vec![Some(all[0].clone())]))
                .is_none()
        );
    }

    #[test]
    fn two_passes_fill_what_one_could_not() {
        let data: Vec<u8> = (0..1500u32).map(|i| (i * 7 + 1) as u8).collect();
        let stream = container::pack("b.bin", &data);
        let p = plan(&spec(0.1, 2), &stream).unwrap();
        let all = frames_of(&p);
        let header = &p.segments[0].header;
        // Lose the first 30 % of the sequence, every frame.
        let lost = all.len() * 3 / 10;
        let mut asm = Assembler::new();
        let mut done = None;
        for (i, f) in all.iter().enumerate() {
            if i < lost {
                continue;
            }
            done = done.or(asm.push(header, &block(vec![Some(f.clone())])));
        }
        assert!(done.is_some(), "{:?}", asm.progress("VK2ABC", 9));
    }

    #[test]
    fn the_front_of_a_file_reads_before_the_rest_is_in() {
        let data: Vec<u8> = (0..1500u32).map(|i| (i * 11) as u8).collect();
        let stream = container::pack("p.jpg", &data);
        let p = plan(&spec(0.3, 1), &stream).unwrap();
        let all = frames_of(&p);
        let header = &p.segments[0].header;
        let mut asm = Assembler::new();
        assert_eq!(asm.front("VK2ABC", 9), None);
        asm.push(header, &block(vec![Some(all[0].clone())]));
        let f = asm
            .front("VK2ABC", 9)
            .expect("name and length are in frame 0");
        assert_eq!((f.name.as_str(), f.total), ("p.jpg", 1500));
        assert_eq!(f.data, &data[..f.data.len()]);
        let one = f.data.len();
        // Frame 2 without frame 1: a gap, so the front does not grow.
        asm.push(header, &block(vec![Some(all[2].clone())]));
        assert_eq!(asm.front("VK2ABC", 9).unwrap().data.len(), one);
        asm.push(header, &block(vec![Some(all[1].clone())]));
        assert!(asm.front("VK2ABC", 9).unwrap().data.len() > one);
        assert_eq!(asm.progress("VK2ABC", 9).unwrap().ptype, PayloadType::File);
    }

    #[test]
    fn progress_counts_distinct_frames_and_a_reused_session_starts_over() {
        let a = container::pack("a", &vec![1u8; 600]);
        let b = container::pack("b", &vec![2u8; 600]);
        let pa = plan(&spec(0.3, 1), &a).unwrap();
        let pb = plan(&spec(0.3, 1), &b).unwrap();
        let (fa, fb) = (frames_of(&pa), frames_of(&pb));
        let header = &pa.segments[0].header;
        let mut asm = Assembler::new();
        asm.push(
            header,
            &block(vec![
                Some(fa[0].clone()),
                Some(fa[0].clone()),
                Some(fa[2].clone()),
            ]),
        );
        let pr = asm.progress("VK2ABC", 9).unwrap();
        assert_eq!((pr.have, pr.need), (2, pa.data_frames));
        assert_eq!(pr.data_held.iter().filter(|b| **b).count(), 2);
        // The same call and session with a different file of the same size: the
        // frames of the two mix, the container check fails and what was held is
        // dropped, so b needs a second pass.
        let mut done = None;
        for f in fb.iter().chain(fb.iter()) {
            done = done.or(asm.push(header, &block(vec![Some(f.clone())])));
        }
        let file = done.expect("b arrives");
        assert_eq!(file.name, "b");
        assert!(file.data.iter().all(|&x| x == 2));
    }
}
