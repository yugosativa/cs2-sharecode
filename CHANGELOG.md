# Changelog

## 0.1.0 (unreleased)

Initial release.

- `ShareCode` with `decode`/`encode`, `FromStr`, `Display`, and optional serde.
- Paste-tolerant decoding: optional prefix in any casing, optional dashes,
  surrounding whitespace.
- Errors naming the problem: `BadPrefix`, `WrongLength`, `InvalidCharacter`,
  `Overflow`.
- Property tests for round-tripping and for never panicking on arbitrary input.
