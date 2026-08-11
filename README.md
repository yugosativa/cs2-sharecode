# cs2-sharecode

[![crates.io](https://img.shields.io/crates/v/cs2-sharecode.svg)](https://crates.io/crates/cs2-sharecode)
[![docs.rs](https://docs.rs/cs2-sharecode/badge.svg)](https://docs.rs/cs2-sharecode)

Encode and decode CS2/CS:GO match share codes.

## Utility

A share code is the string CS2 gives you for "share this match". It is a 144-bit
value carrying the triple the Steam Game Coordinator needs to hand back a demo
URL: `(match_id, outcome_id, token)`.

```rust
use cs2_sharecode::ShareCode;

let code: ShareCode = "CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK".parse()?;

assert_eq!(code.match_id,   3_230_642_215_713_767_580);
assert_eq!(code.outcome_id, 3_230_647_599_455_273_103);
assert_eq!(code.token,      55_788);

assert_eq!(code.to_string(), "CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK");
```

Turning that triple into a replay URL is
[cs2-gc](https://github.com/yugosativa/cs2-gc)'s job.

## Usage

```toml
[dependencies]
cs2-sharecode = "0.1"
```

serde support is behind a feature flag, off by default:

```toml
cs2-sharecode = { version = "0.1", features = ["serde"] }
```

`Serialize` and `Deserialize` both speak the canonical `CSGO-…` string rather
than the decoded triple.

## Behaviour

Codes normally arrive from a paste box, so `decode` is tolerant about wrapping
and strict about everything else. All of these give the same value:

```text
CSGO-GADqf-jjyJ8-cSP2r-smZRo-TO2xK
  csgo-GADqf-jjyJ8-cSP2r-smZRo-TO2xK
GADqf-jjyJ8-cSP2r-smZRo-TO2xK
GADqfjjyJ8cSP2rsmZRoTO2xK
```

Anything else gets an error naming the problem: a wrong prefix, a wrong length,
or the offending character and its index. `decode` never panics on arbitrary
input, which a property test enforces.

There is no silent truncation. 57^25 is about 2^145.9, so a well-formed string
can encode a number that does not fit in 144 bits; it is rejected as `Overflow`
rather than wrapped.

Encoding is total. Every `(u64, u64, u16)` triple has a canonical string, and
`decode(encode(x)) == x` over the whole space. Both directions are
property-tested.

No unsafe, and no dependencies beyond `thiserror`.

## Correctness

Confirmed against the reference implementation in
[ValvePython/csgo](https://github.com/ValvePython/csgo/blob/master/csgo/sharecode.py),
and the published test vector from
[akiver/csgo-sharecode](https://github.com/akiver/csgo-sharecode) is checked in
both directions.

The 144-bit endian swap collapses to something simpler than it looks. The
big-endian byte string of the base-57 number is the little-endian concatenation
`[match_id | outcome_id | token]`. That single 18-byte buffer is the only
representation this crate keeps, which is why encode and decode are the same
buffer read two ways.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT).

Contributions to this crate shall be dual licensed as above, without any additional terms or conditions.
