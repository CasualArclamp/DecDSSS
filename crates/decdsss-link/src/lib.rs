// made by CasualArclamp
//! The link layer: what rides in the frames. A file is wrapped in a small
//! container and cut into data shards; the sender adds coded shards (Cauchy
//! Reed–Solomon over GF(2^16)), so any `count` distinct frames rebuild the file,
//! however they are lost, and each further pass sends new coded frames. The
//! receiver gathers frames from any number of segments and passes until the
//! file is whole.

pub mod assemble;
pub mod carousel;
pub mod compress;
pub mod container;
pub mod cq;
pub mod erasure;
pub mod live;
pub mod rxstats;
pub mod send;
pub mod text;
pub mod voice;

pub use assemble::{
    Assembler, Front, LiveChunk, Progress, ReceivedFile, ReceivedVoice, VoiceProgress,
};
pub use send::{
    Plan, SendSpec, Timeline, air_seconds, max_stream_bytes, plan, plan_passes, segments, timeline,
};
pub use text::plan_text;
pub use voice::{VoicePlan, VoiceSpec, plan_voice};
