# AGENTS.md

`no_std`, currently zero-dependency NMEA 0183 parser library. It is the transport-agnostic data-ingestion layer for an ESP32-C6 cycling computer: firmware reads bytes from the PA1010D GPS over I2C and feeds them in. `README.md` is the API spec and usage example; there is no CI. When this file and the code disagree, the code wins.

## Hard constraints

- Library code must build without `std` or `alloc`. Use `core::`, fixed arrays, and stack buffers; no `Vec`, `String`, `format!`, or `println!` in library code.
- `cargo test` builds with `std` because `src/lib.rs` uses `#![cfg_attr(not(test), no_std)]`. A `std::` import can pass tests and still break `cargo build`; always run both.
- Keep parsing integer/fixed-point only. Coordinates are degrees x 1e7, speed is mm/s, course/heading is millidegrees, time is milliseconds since UTC midnight, and dates keep the raw two-digit year.
- Never panic on untrusted input. Malformed, truncated, overlong, and non-ASCII input must return errors, and arithmetic must use checked operations.
- Keep the parser independent of ESP HAL, UART, async runtime, and UI code. The firmware layer should feed bytes in and consume parsed values.
- Do not add dependencies casually; anything added must support `no_std` and ideally no allocation.

## Commands

This crate is a member of the root workspace: run `cargo test -p nmea` from the repo root, or `cargo test` from the crate directory. `Cargo.lock` and the root `.gitignore` live at the repo root.

- `cargo build` — required check for `no_std` compatibility.
- `cargo test` — 89 unit tests and 9 integration tests pass (8 in `tests/end_to_end.rs`, 1 in `tests/pipeline.rs`).
- `cargo test rmc::tests::coord_known_values` — run one test by module path.
- `cargo test --test pipeline` — run only `tests/pipeline.rs`.
- `cargo test --test end_to_end` — run the raw-byte pipeline tests.
- `cargo fmt --check` / `cargo clippy --all-targets` — useful, but clippy still has a few style warnings (type complexity, `repeat_n`). Don't clean unrelated warnings.
- `cargo run --example replay` — parse `tests/data/sample.nmea` through `NmeaParser`.

## Public API direction

The firmware-facing API is a streaming `NmeaParser` that accepts raw bytes and
returns parsed `Sentence` values only when a line is complete. `parse_full_sentence`
is the public line-level entry point for callers that already frame their own lines.

## Architecture

Data flow: bytes -> `LineAssembler` (82-byte NMEA line limit, resyncs on `$` and drops overlong lines) -> `parse_full_sentence` -> `verify_checksum` (XOR, requires `$...*HH`) -> per-type `parse_*` parsers.

- `parse_full_sentence` accepts a whole `$...*HH` line (a trailing `\r\n`, `\n`, or `\r` is optional), verifies the checksum, splits the talker+sentence ID from the comma fields, then dispatches to RMC/GGA/GSA. Unsupported, proprietary, or malformed sentence types return `Ok(Sentence::Unknown)`.
- `verify_checksum` returns the full payload between `$` and `*` (`GPGGA,123519,...`). The `parse_*` functions (`parse_rmc`, `parse_gga`, `parse_gsa`) expect only the fields after the sentence ID (`123519,...` for GGA/RMC, `A,3,...` for GSA).
- `lib.rs` exports `Date`, `NmeaError`, `Gga`, `Gsa`, `GsaMode`, `FixType`, `NmeaParser`, `Rmc`, `RmcStatus`, `Sentence`, and `parse_full_sentence`. `LineAssembler`, `MAX_LINE`, `verify_checksum`, and the `parse_*` helpers are crate-internal. Parsed fields are private and exposed through read-only getters.

## NMEA specifics

- Talker IDs vary (`GP`, `GN`, `GL`, ...). Identify the sentence type from the three characters after the talker; do not hardcode `$GP`.
- `tests/data/sample.nmea` contains GP/GN variants of RMC, GGA, and GSA, plus currently unsupported VTG, GLL, ZDA, and GSV sentences.
- Empty comma fields mean “unavailable” and are now stored as `None`. Use the getters to distinguish a missing value from a real zero.
- GSA has 12 PRN fields, so its PDOP/HDOP/VDOP fields are at comma columns 14/15/16; a trailing system ID may follow.
