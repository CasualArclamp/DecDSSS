// made by CasualArclamp
//! The file container. Two forms:
//!
//! - plain: `"DS" | name_len | name | length (u32, big endian) | data |
//!   CRC-32 of data`;
//! - compressed: `"DC" | name_len | name | method (3 bytes) | original length
//!   (u32) | length (u32) | packed data | CRC-32 of the original data`.
//!
//! The frames carry this stream, zero-padded to a whole number of frames; the
//! length says where it ends. `pack_auto` picks the compressed form when it is
//! smaller. Receivers before v0.0.11 know only the plain form.

use decdsss_fec::crc::crc32;

use crate::compress::{self, Method};

const MAGIC: &[u8; 2] = b"DS";
const MAGIC_Z: &[u8; 2] = b"DC";

/// Longest file name stored.
pub const NAME_MAX: usize = 100;

/// The name as stored: cut to `NAME_MAX` bytes, without a directory part.
fn stored_name(name: &str) -> Vec<u8> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut name: Vec<u8> = base.bytes().take(NAME_MAX).collect();
    // Keep it valid UTF-8 if the cut fell inside a character.
    while std::str::from_utf8(&name).is_err() {
        name.pop();
    }
    name
}

/// Wraps a file in the plain form. The name is cut to `NAME_MAX` bytes and
/// stripped of any directory part.
pub fn pack(name: &str, data: &[u8]) -> Vec<u8> {
    let name = stored_name(name);
    let mut v = Vec::with_capacity(data.len() + name.len() + 11);
    v.extend_from_slice(MAGIC);
    v.push(name.len() as u8);
    v.extend_from_slice(&name);
    v.extend_from_slice(&(data.len() as u32).to_be_bytes());
    v.extend_from_slice(data);
    v.extend_from_slice(&crc32(data).to_be_bytes());
    v
}

/// Wraps a file in the compressed form with `method`; `packed` is `data`
/// compressed.
fn pack_compressed(name: &str, data: &[u8], method: Method, packed: &[u8]) -> Vec<u8> {
    let name = stored_name(name);
    let mut v = Vec::with_capacity(packed.len() + name.len() + 18);
    v.extend_from_slice(MAGIC_Z);
    v.push(name.len() as u8);
    v.extend_from_slice(&name);
    v.extend_from_slice(&method.to_bytes());
    v.extend_from_slice(&(data.len() as u32).to_be_bytes());
    v.extend_from_slice(&(packed.len() as u32).to_be_bytes());
    v.extend_from_slice(packed);
    v.extend_from_slice(&crc32(data).to_be_bytes());
    v
}

/// Wraps a file in whichever form is shorter: compressed (the best of LZMA2
/// and PPMd, `compress::best`) or plain. A JPEG or a ZIP stays plain, so a
/// picture's front can still be drawn while it arrives. Also gives the method
/// used, if any.
pub fn pack_auto(name: &str, data: &[u8]) -> (Vec<u8>, Option<Method>) {
    let plain = pack(name, data);
    if let Some((m, packed)) = compress::best(data) {
        let z = pack_compressed(name, data, m, &packed);
        if z.len() < plain.len() {
            return (z, Some(m));
        }
    }
    (plain, None)
}

/// The layout of a container's head.
struct Head {
    /// The "DC" form.
    compressed: bool,
    name_len: usize,
    /// Where the data (packed data for the compressed form) starts.
    data_at: usize,
    /// Its declared length.
    data_len: usize,
}

fn head(bytes: &[u8]) -> Option<Head> {
    if bytes.len() < 3 {
        return None;
    }
    let compressed = match &bytes[..2] {
        m if m == MAGIC => false,
        m if m == MAGIC_Z => true,
        _ => return None,
    };
    let n = usize::from(bytes[2]);
    // The compressed form has the method and the original length (7 bytes)
    // between the name and the length.
    let at = 3 + n + if compressed { 7 } else { 0 };
    let len: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(Head {
        compressed,
        name_len: n,
        data_at: at + 4,
        data_len: u32::from_be_bytes(len) as usize,
    })
}

/// Total bytes of the container whose first bytes are `head_bytes`, if they
/// hold enough of the front to say.
pub fn total_len(head_bytes: &[u8]) -> Option<usize> {
    let h = head(head_bytes)?;
    Some(h.data_at + h.data_len + 4)
}

/// A container's front: its name, the bytes of data in `head_bytes` so far
/// (cut at the declared length) and the declared length. `None` while the
/// name and length are not all in, and always for the compressed form, whose
/// front cannot be read until the whole file is in.
pub fn peek(head_bytes: &[u8]) -> Option<(String, &[u8], usize)> {
    let h = head(head_bytes)?;
    if h.compressed {
        return None;
    }
    let name = std::str::from_utf8(&head_bytes[3..3 + h.name_len])
        .ok()?
        .to_string();
    let have = &head_bytes[h.data_at..];
    Some((name, &have[..have.len().min(h.data_len)], h.data_len))
}

/// The name in a container's front, for either form: the name is plain text in the
/// compressed form too. `None` while the name is not all in.
pub fn name(head_bytes: &[u8]) -> Option<String> {
    let h = head(head_bytes)?;
    std::str::from_utf8(head_bytes.get(3..3 + h.name_len)?)
        .ok()
        .map(str::to_string)
}

/// Unwraps a container of either form (trailing padding is ignored) and
/// expands a compressed one. `None` if it is cut short, not a container, uses
/// an unknown method or fails its CRC.
pub fn unpack(bytes: &[u8]) -> Option<(String, Vec<u8>)> {
    let h = head(bytes)?;
    let total = h.data_at + h.data_len + 4;
    let bytes = bytes.get(..total)?;
    let n = h.name_len;
    let name = std::str::from_utf8(&bytes[3..3 + n]).ok()?.to_string();
    let body = &bytes[h.data_at..total - 4];
    let crc = u32::from_be_bytes(bytes[total - 4..].try_into().ok()?);
    let data = if h.compressed {
        let method = Method::from_bytes(bytes[3 + n..6 + n].try_into().ok()?)?;
        let len = u32::from_be_bytes(bytes[6 + n..10 + n].try_into().ok()?) as usize;
        compress::expand(method, body, len)?
    } else {
        body.to_vec()
    };
    (crc32(&data) == crc).then_some((name, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_padding() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let mut c = pack("pics/holiday.webp", &data);
        let len = c.len();
        c.extend_from_slice(&[0; 40]);
        assert_eq!(total_len(&c[..20]), Some(len));
        assert_eq!(unpack(&c), Some(("holiday.webp".to_string(), data)));
    }

    #[test]
    fn peek_gives_the_front_before_the_rest_is_in() {
        let data: Vec<u8> = (0..300u32).map(|i| i as u8).collect();
        let c = pack("p.jpg", &data);
        assert_eq!(peek(&c[..9]), None, "name in, length not yet");
        let (name, have, len) = peek(&c[..50]).unwrap();
        assert_eq!((name.as_str(), len), ("p.jpg", 300));
        assert_eq!(have, &data[..have.len()]);
        assert_eq!(have.len(), 50 - 12);
        // The CRC and padding after the data are not data.
        let mut whole = c.clone();
        whole.extend_from_slice(&[0; 20]);
        assert_eq!(peek(&whole).unwrap().1, &data[..]);
    }

    #[test]
    fn the_name_is_readable_in_both_forms() {
        let text = "<p>RNEI</p>\n".repeat(60);
        let (c, m) = pack_auto("RNEI31.html", text.as_bytes());
        assert!(m.is_some());
        assert_eq!(peek(&c), None, "the data of a compressed file has no front");
        assert_eq!(name(&c[..40]).as_deref(), Some("RNEI31.html"));
        assert_eq!(name(&pack("p.jpg", b"abc")).as_deref(), Some("p.jpg"));
        assert_eq!(name(&c[..9]), None);
    }

    #[test]
    fn rejects_damage_and_truncation() {
        let c = pack("a.txt", b"hello world");
        let mut bad = c.clone();
        bad[10] ^= 1;
        assert_eq!(unpack(&bad), None);
        assert_eq!(unpack(&c[..c.len() - 1]), None);
        assert_eq!(unpack(b"XX\x00"), None);
        assert_eq!(total_len(b"DS"), None);
    }

    #[test]
    fn text_goes_compressed_and_comes_back() {
        let text = "<p>CQ CQ de VK2ABC, DS8 1/2 on 7.074 MHz.</p>\n".repeat(40);
        let (c, m) = pack_auto("dir/log.html", text.as_bytes());
        assert!(m.is_some());
        assert!(c.len() * 4 < text.len(), "{} of {}", c.len(), text.len());
        assert_eq!(&c[..2], b"DC");
        let mut padded = c.clone();
        padded.extend_from_slice(&[0; 33]);
        assert_eq!(total_len(&c[..30]), Some(c.len()));
        assert_eq!(peek(&padded), None, "no front for a compressed file");
        assert_eq!(
            unpack(&padded),
            Some(("log.html".to_string(), text.into_bytes()))
        );
    }

    #[test]
    fn incompressible_data_stays_plain() {
        let mut x = 12345u32;
        let data: Vec<u8> = (0..3000)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 24) as u8
            })
            .collect();
        assert_eq!(pack_auto("p.jpg", &data), (pack("p.jpg", &data), None));
    }

    #[test]
    fn damaged_compressed_container_is_refused() {
        let text = "hello hello hello hello hello hello hello world ".repeat(10);
        let (c, _) = pack_auto("", text.as_bytes());
        for i in [3, 6, 15, c.len() - 2] {
            let mut bad = c.clone();
            bad[i] ^= 0x10;
            assert_eq!(unpack(&bad), None, "byte {i}");
        }
    }

    #[test]
    fn long_names_are_cut_on_a_character_boundary() {
        let name = "é".repeat(80); // 160 bytes
        let (n, _) = unpack(&pack(&name, b"x")).unwrap();
        assert!(n.len() <= NAME_MAX && n.chars().all(|c| c == 'é'));
    }
}
