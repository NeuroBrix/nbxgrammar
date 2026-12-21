# Changelog

All notable changes to nbxgrammar are documented in this file. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.3] - Unreleased

### Fixed
- **A part that may be empty ends without a byte.** A repetition with `min` 0 (and a sequence whose parts all are
  such) could not end while it had not begun: the output was refused at an end of sequence right before it
  (`{"seq": [{"lit": "a"}, {"repeat": {"lit": "b"}, "min": 0, "max": 1}]}` took `ab` but not `a`; that repetition
  alone refused the empty output), and the mask left out a token step of its parent there (a tool-call envelope whose
  calls each end with an optional newline refused the end, and the next call's opening marker, right after a call).
  Bytes and token steps fed one by one already ended such a part; the end of sequence and the token steps of the mask
  now say the same: the matcher settles an unstarted part that may be empty, and the token steps that may open a part
  look past the empty parts before it. The bytes that may open a repetition with `min` 0, or a sequence whose first
  parts may be empty, are counted the same way: a repetition whose item opens with a part that may be empty, which
  never opened an item before, now opens one greedily like any other repetition. The recorded golden masks are
  unchanged, the C ABI is the same.

### Added
- `tests/nullable.rs`: the optional root, the sequence ending before an optional part, the envelope with markers as
  token steps (with and without `max` 1), each test naming the change of the matcher it catches; the installed
  wheel's test of the same envelope.

## [0.1.2] - 2026-12-10

### Added
- **Windows on ARM: a wheel.** `py3-none-win_arm64`, built natively on a Windows 11 ARM64 runner and tested there like
  the other five (the crate's oracle tests and the installed wheel's tests), so `pip install nbxgrammar` on Windows
  ARM64 no longer falls back to the sdist and its Rust toolchain. Nothing else changes: the same masks, the same C ABI.

## [0.1.1] - 2026-11-11

### Changed
- **Nothing a caller sees**: the same masks, the same C ABI (the ten exported symbols, unchanged), the same speed
  (about 92 µs a step on Qwen3's 151 936 tokens over the oracle's walks, before and after). Inside, the brick follows
  NeuroBrix's bricks rule: the matcher's frames are its own (the vocabulary and the C ABI ask it `in_plain_string`,
  `finish`, and keep an opaque `State` that `Matcher::resume` refuses against another grammar, by name), and no
  function is longer than 53 code lines - `Matcher::feed` was 173, now one method per frame kind; the schema
  compiler's keyword check, literals, choices and repetitions are named functions.

### Added
- `tests/golden_masks.rs`: the masks of fixed walks over ten grammars, hashed and recorded on 0.1.0 before the change
  above, reproduced by it with the file untouched; `tests/contract.rs`: the matcher's contract from outside the crate.
- CI denies `clippy::too_many_lines` at the threshold of `clippy.toml`.

## [0.1.0] - 2026-11-10

### Added
- **The grammar engine**: a JSON Schema subset and grammar descriptions (literals, schemas, sequences, choices,
  repetitions, free text up to a terminator or a special token, token ids) compiled into a matcher; per-step token
  masks over a tokenizer's byte vocabulary, string-safe and free-text tokens cached once per vocabulary; any constraint
  it cannot enforce refused by name.
- **The Python package**: `Grammar.json_schema`, `Grammar.description`, `Vocab`, `Matcher.mask / advance / accepting`,
  through the library's C ABI with `ctypes`; one wheel per platform (`py3-none-<platform>`) for Linux x86_64 and
  aarch64, macOS arm64 and x86_64, Windows x86_64.
