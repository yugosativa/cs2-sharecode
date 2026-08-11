//! CS2/CS:GO match share codes, `CSGO-xxxxx-xxxxx-xxxxx-xxxxx-xxxxx`.
//!
//! A share code is a 144-bit value written as 25 digits in a 57-character
//! alphabet, byte-reversed. It carries the triple the Steam Game Coordinator
//! needs to hand back a demo URL: `(match_id, outcome_id, token)`.
//!
//! ```
//! use cs2_sharecode::ShareCode;
//!
//! let code: ShareCode = "CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK".parse()?;
//! assert_eq!(code.match_id, 3_230_642_215_713_767_580);
//! assert_eq!(code.outcome_id, 3_230_647_599_455_273_103);
//! assert_eq!(code.token, 55_788);
//!
//! // Encoding is total and round-trips.
//! assert_eq!(code.to_string(), "CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK");
//! # Ok::<(), cs2_sharecode::ShareCodeError>(())
//! ```
//!
//! # The format
//!
//! Confirmed against `ValvePython/csgo`,
//! <https://github.com/ValvePython/csgo/blob/master/csgo/sharecode.py>:
//!
//! ```text
//! strip "CSGO-" and all dashes, reverse the string
//! a = fold(a * 57 + dictionary.index(c))          // 25 base-57 digits
//! a = swap_endianness_144(a)                      // reverse the 18 bytes
//! match_id   = a        & 0xFFFF_FFFF_FFFF_FFFF   // bits   0..64
//! outcome_id = a >> 64  & 0xFFFF_FFFF_FFFF_FFFF   // bits  64..128
//! token      = a >> 128 & 0xFFFF                  // bits 128..144
//! ```
//!
//! The big-endian byte string of the base-57 number is exactly the
//! little-endian concatenation `[match_id | outcome_id | token]`, so the swap
//! is implicit and that 18-byte buffer is the only representation kept.

#![forbid(unsafe_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]

use std::fmt;
use std::str::FromStr;

/// The 57-character alphabet. `I`, `O`, `l`, `0`, and `1` are excluded.
pub const DICTIONARY: &str = "ABCDEFGHJKLMNOPQRSTUVWXYZabcdefhijkmnopqrstuvwxyz23456789";

const BASE: u32 = 57;
/// Payload characters, excluding the prefix and separators.
pub const DIGITS: usize = 25;
const GROUP: usize = 5;
/// 144 bits.
const BYTES: usize = 18;
const PREFIX: &str = "CSGO";

/// Byte ranges of `match_id`, `outcome_id`, and `token` in the 18-byte buffer.
pub const SPLIT: [(usize, usize); 3] = [(0, 8), (8, 16), (16, 18)];

/// The error returned by [`decode`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShareCodeError {
    #[error("share code is empty")]
    Empty,
    #[error("expected a `CSGO-` prefix, found `{found}`")]
    BadPrefix { found: String },
    #[error("expected {DIGITS} share code characters, found {found}")]
    WrongLength { found: usize },
    #[error("invalid share code character {ch:?} at position {index}")]
    InvalidCharacter { ch: char, index: usize },
    /// 57^25 is about 2^145.9, so a well-formed payload can exceed 144 bits.
    #[error("share code is outside the 144-bit share code space")]
    Overflow,
}

/// A decoded share code. [`Display`](fmt::Display), [`FromStr`] and serde all
/// speak the canonical `CSGO-…` string rather than the fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShareCode {
    pub match_id: u64,
    pub outcome_id: u64,
    /// Also referred to as the TV port.
    pub token: u16,
}

impl ShareCode {
    pub const fn new(match_id: u64, outcome_id: u64, token: u16) -> Self {
        Self {
            match_id,
            outcome_id,
            token,
        }
    }

    /// See [`decode`] for the accepted forms.
    pub fn decode(input: &str) -> Result<Self, ShareCodeError> {
        decode(input)
    }

    pub fn encode(&self) -> String {
        encode(self)
    }

    fn to_bytes(self) -> [u8; BYTES] {
        let mut buf = [0u8; BYTES];
        buf[SPLIT[0].0..SPLIT[0].1].copy_from_slice(&self.match_id.to_le_bytes());
        buf[SPLIT[1].0..SPLIT[1].1].copy_from_slice(&self.outcome_id.to_le_bytes());
        buf[SPLIT[2].0..SPLIT[2].1].copy_from_slice(&self.token.to_le_bytes());
        buf
    }

    fn from_bytes(buf: [u8; BYTES]) -> Self {
        let mut m = [0u8; 8];
        let mut o = [0u8; 8];
        let mut t = [0u8; 2];
        m.copy_from_slice(&buf[SPLIT[0].0..SPLIT[0].1]);
        o.copy_from_slice(&buf[SPLIT[1].0..SPLIT[1].1]);
        t.copy_from_slice(&buf[SPLIT[2].0..SPLIT[2].1]);
        Self {
            match_id: u64::from_le_bytes(m),
            outcome_id: u64::from_le_bytes(o),
            token: u16::from_le_bytes(t),
        }
    }
}

/// `buf = buf * BASE + digit`, big-endian. Errors on a 19th byte.
fn mul_add(buf: &mut [u8; BYTES], digit: u8) -> Result<(), ShareCodeError> {
    let mut carry = u32::from(digit);
    for byte in buf.iter_mut().rev() {
        let t = u32::from(*byte) * BASE + carry;
        *byte = (t & 0xFF) as u8;
        carry = t >> 8;
    }
    if carry == 0 {
        Ok(())
    } else {
        Err(ShareCodeError::Overflow)
    }
}

/// `buf /= BASE`, big-endian long division, returning the remainder.
fn div_rem(buf: &mut [u8; BYTES]) -> u8 {
    let mut rem = 0u32;
    for byte in buf.iter_mut() {
        let cur = (rem << 8) | u32::from(*byte);
        *byte = (cur / BASE) as u8;
        rem = cur % BASE;
    }
    rem as u8
}

fn digit_of(ch: char) -> Option<u8> {
    let b = u8::try_from(u32::from(ch)).ok()?;
    DICTIONARY
        .as_bytes()
        .iter()
        .position(|&d| d == b)
        .map(|i| i as u8)
}

fn normalize(input: &str) -> Result<Vec<char>, ShareCodeError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(ShareCodeError::Empty);
    }

    let rest = if s.len() >= PREFIX.len()
        && s.is_char_boundary(PREFIX.len())
        && s[..PREFIX.len()].eq_ignore_ascii_case(PREFIX)
    {
        let tail = &s[PREFIX.len()..];
        tail.strip_prefix('-').unwrap_or(tail)
    } else {
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() == GROUP + 1 {
            return Err(ShareCodeError::BadPrefix {
                found: parts[0].to_string(),
            });
        }
        s
    };

    let body: Vec<char> = rest.chars().filter(|c| *c != '-').collect();
    if body.len() != DIGITS {
        return Err(ShareCodeError::WrongLength { found: body.len() });
    }
    Ok(body)
}

/// Decodes a match share code. The `CSGO` prefix, the separators, and
/// surrounding whitespace are optional; the prefix is case-insensitive.
///
/// ```
/// # use cs2_sharecode::{decode, ShareCode};
/// let want = ShareCode::new(3_230_642_215_713_767_580, 3_230_647_599_455_273_103, 55_788);
/// assert_eq!(decode("  csgo-GADqf-jjyJ8-cSP2r-smZRo-TO2xK\n")?, want);
/// assert_eq!(decode("GADqfjjyJ8cSP2rsmZRoTO2xK")?, want);
/// # Ok::<(), cs2_sharecode::ShareCodeError>(())
/// ```
pub fn decode(input: &str) -> Result<ShareCode, ShareCodeError> {
    let body = normalize(input)?;

    let mut digits = [0u8; DIGITS];
    for (i, &ch) in body.iter().enumerate() {
        digits[i] = digit_of(ch).ok_or(ShareCodeError::InvalidCharacter { ch, index: i })?;
    }

    // The reference reverses before folding: last character, highest digit.
    let mut buf = [0u8; BYTES];
    for &d in digits.iter().rev() {
        mul_add(&mut buf, d)?;
    }

    Ok(ShareCode::from_bytes(buf))
}

/// Encodes a share code. Total: `decode(&encode(&c))` is `c` for all `c`.
///
/// ```
/// # use cs2_sharecode::{encode, ShareCode};
/// assert_eq!(
///     encode(&ShareCode::new(0, 0, 0)),
///     "CSGO-AAAAA-AAAAA-AAAAA-AAAAA-AAAAA"
/// );
/// ```
pub fn encode(code: &ShareCode) -> String {
    let mut buf = code.to_bytes();

    let mut digits = [0u8; DIGITS];
    for slot in digits.iter_mut() {
        *slot = div_rem(&mut buf);
    }
    debug_assert!(
        buf.iter().all(|b| *b == 0),
        "25 base-57 digits must exhaust 144 bits"
    );

    let mut out = String::with_capacity(PREFIX.len() + DIGITS + GROUP);
    out.push_str(PREFIX);
    for (i, &d) in digits.iter().enumerate() {
        if i % GROUP == 0 {
            out.push('-');
        }
        out.push(DICTIONARY.as_bytes()[usize::from(d)] as char);
    }
    out
}

impl fmt::Display for ShareCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&encode(self))
    }
}

impl FromStr for ShareCode {
    type Err = ShareCodeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        decode(s)
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl serde::Serialize for ShareCode {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&encode(self))
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de> serde::Deserialize<'de> for ShareCode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl serde::de::Visitor<'_> for Visitor {
            type Value = ShareCode;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a `CSGO-…` share code string")
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<ShareCode, E> {
                decode(v).map_err(E::custom)
            }
        }

        d.deserialize_str(Visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// From <https://github.com/akiver/csgo-sharecode#readme>.
    const VECTOR_CODE: &str = "CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK";
    const VECTOR: ShareCode =
        ShareCode::new(3_230_642_215_713_767_580, 3_230_647_599_455_273_103, 55_788);

    #[test]
    fn published_vector_decodes() {
        assert_eq!(decode(VECTOR_CODE).unwrap(), VECTOR);
    }

    #[test]
    fn published_vector_encodes() {
        assert_eq!(encode(&VECTOR), VECTOR_CODE);
        assert_eq!(VECTOR.to_string(), VECTOR_CODE);
    }

    #[test]
    fn all_zero_is_the_all_a_code() {
        assert_eq!(
            encode(&ShareCode::new(0, 0, 0)),
            "CSGO-AAAAA-AAAAA-AAAAA-AAAAA-AAAAA"
        );
        assert_eq!(
            decode("CSGO-AAAAA-AAAAA-AAAAA-AAAAA-AAAAA").unwrap(),
            ShareCode::new(0, 0, 0)
        );
    }

    #[test]
    fn the_field_split_is_little_endian_within_a_144_bit_buffer() {
        let one = ShareCode::new(1, 0, 0);
        assert_eq!(decode(&encode(&one)).unwrap(), one);
        assert_eq!(one.to_bytes()[0], 1);
        assert_eq!(ShareCode::new(0, 0, 1).to_bytes()[16], 1);
    }

    #[test]
    fn max_value_round_trips() {
        let max = ShareCode::new(u64::MAX, u64::MAX, u16::MAX);
        assert_eq!(decode(&encode(&max)).unwrap(), max);
    }

    #[test]
    fn tolerates_what_a_paste_box_produces() {
        let expected = VECTOR;
        for input in [
            "  CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK\n",
            "\tCSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK ",
            "csgo-GADqf-jjyJ8-cSP2r-smZRo-TO2xK",
            "CsGo-GADqf-jjyJ8-cSP2r-smZRo-TO2xK",
            "GADqf-jjyJ8-cSP2r-smZRo-TO2xK",
            "CSGOGADqfjjyJ8cSP2rsmZRoTO2xK",
            "GADqfjjyJ8cSP2rsmZRoTO2xK",
        ] {
            assert_eq!(decode(input).unwrap(), expected, "input: {input:?}");
        }
    }

    #[test]
    fn rejects_empty_input() {
        assert_eq!(decode("").unwrap_err(), ShareCodeError::Empty);
        assert_eq!(decode("   \n").unwrap_err(), ShareCodeError::Empty);
    }

    #[test]
    fn rejects_a_foreign_prefix() {
        let err = decode("STEAM-GADqf-jjyJ8-cSP2r-smZRo-TO2xK").unwrap_err();
        assert_eq!(
            err,
            ShareCodeError::BadPrefix {
                found: "STEAM".into()
            }
        );
    }

    #[test]
    fn rejects_wrong_length() {
        assert_eq!(
            decode("CSGO-GADqf-jjyJ8-cSP2r-smZRo").unwrap_err(),
            ShareCodeError::WrongLength { found: 20 }
        );
        assert_eq!(
            decode("CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK-AAAAA").unwrap_err(),
            ShareCodeError::WrongLength { found: 30 }
        );
    }

    #[test]
    fn rejects_characters_outside_the_dictionary() {
        // `I`, `O`, `l`, `0`, `1` are not in the alphabet.
        for (code, ch, index) in [
            ("CSGO-IADqf-jjyJ8-cSP2r-smZRo-TO2xK", 'I', 0),
            ("CSGO-GADqf-jjyJ0-cSP2r-smZRo-TO2xK", '0', 9),
            ("CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xl", 'l', 24),
            ("CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2x€", '€', 24),
        ] {
            assert_eq!(
                decode(code).unwrap_err(),
                ShareCodeError::InvalidCharacter { ch, index },
                "code: {code}"
            );
        }
    }

    #[test]
    fn rejects_codes_above_the_144_bit_space() {
        // 57^25 > 2^144, so the top of the alphabet in every position overflows.
        let all_max = "9".repeat(DIGITS);
        assert_eq!(decode(&all_max).unwrap_err(), ShareCodeError::Overflow);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_speaks_the_canonical_string() {
        let json = serde_json::to_string(&VECTOR).unwrap();
        assert_eq!(json, format!("\"{VECTOR_CODE}\""));
        assert_eq!(serde_json::from_str::<ShareCode>(&json).unwrap(), VECTOR);
        assert!(serde_json::from_str::<ShareCode>("\"nope\"").is_err());
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_deserializes_from_owned_and_escaped_strings() {
        let escaped = "\"CSGO\\u002dGADqf-jjyJ8-cSP2r-smZRo-TO2xK\"";
        assert_eq!(serde_json::from_str::<ShareCode>(escaped).unwrap(), VECTOR);
    }

    #[test]
    fn from_str_and_display_agree() {
        let parsed: ShareCode = VECTOR_CODE.parse().unwrap();
        assert_eq!(parsed, VECTOR);
        assert_eq!(parsed.to_string(), VECTOR_CODE);
    }

    prop_compose! {
        fn any_code()(m in any::<u64>(), o in any::<u64>(), t in any::<u16>()) -> ShareCode {
            ShareCode::new(m, o, t)
        }
    }

    proptest! {
        #[test]
        fn decode_of_encode_is_identity(v in any_code()) {
            prop_assert_eq!(decode(&encode(&v)).unwrap(), v);
        }

        #[test]
        fn encode_of_decode_is_identity(v in any_code()) {
            let code = encode(&v);
            prop_assert_eq!(encode(&decode(&code).unwrap()), code);
        }

        #[test]
        fn arbitrary_dictionary_strings_never_panic(idx in prop::collection::vec(0usize..57, DIGITS)) {
            let raw: String = idx.iter().map(|&i| DICTIONARY.as_bytes()[i] as char).collect();
            match decode(&raw) {
                Ok(v) => prop_assert_eq!(encode(&v), format!("CSGO-{}-{}-{}-{}-{}",
                    &raw[0..5], &raw[5..10], &raw[10..15], &raw[15..20], &raw[20..25])),
                Err(e) => prop_assert_eq!(e, ShareCodeError::Overflow),
            }
        }

        #[test]
        fn arbitrary_text_never_panics(s in ".{0,80}") {
            let _ = decode(&s);
        }
    }
}
