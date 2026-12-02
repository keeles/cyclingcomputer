#![cfg_attr(not(test), no_std)]

mod checksum;
mod date;
mod error;
mod gga;
mod gsa;
mod line;
mod parse;
mod rmc;

use crate::{
    checksum::verify_checksum, gga::parse_gga, gsa::parse_gsa, line::LineAssembler, rmc::parse_rmc,
};

pub use date::Date;
pub use error::NmeaError;
pub use gga::Gga;
pub use gsa::{FixType, Gsa, GsaMode};
pub use rmc::{Rmc, RmcStatus};

#[derive(Debug)]
pub enum Sentence {
    Rmc(Rmc),
    Gga(Gga),
    Gsa(Gsa),
    Unknown,
}

pub struct NmeaParser {
    asm: LineAssembler,
}

impl NmeaParser {
    pub const fn new() -> Self {
        let asm = LineAssembler::new();
        NmeaParser { asm }
    }

    pub fn feed(&mut self, byte: u8) -> Option<Result<Sentence, NmeaError>> {
        self.asm
            .push_byte(byte)
            .map(|line| line.and_then(parse_full_sentence))
    }

    pub fn reset(&mut self) {
        self.asm = LineAssembler::new();
    }
}

impl Default for NmeaParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Parses one complete `$...*HH` sentence.
///
/// A trailing `\r\n`, `\n`, or `\r` is optional, so callers can pass a raw
/// line straight through. Unsupported, proprietary, or malformed sentence
/// types return `Ok(Sentence::Unknown)`.
pub fn parse_full_sentence(line: &[u8]) -> Result<Sentence, NmeaError> {
    let line = strip_line_ending(line);
    let body = verify_checksum(line)?;

    let mut parts = body.splitn(2, |&b| b == b',');
    let prefix = parts.next().unwrap_or(&[]);
    let fields = parts.next().unwrap_or(&[]);

    // Standard sentences are a 2-byte talker plus a 3-byte sentence type.
    // Anything shorter, longer, or unknown is not ours to parse.
    let Some(sentence_type) = prefix.get(2..) else {
        return Ok(Sentence::Unknown);
    };

    match sentence_type {
        b"RMC" => Ok(Sentence::Rmc(parse_rmc(fields)?)),
        b"GGA" => Ok(Sentence::Gga(parse_gga(fields)?)),
        b"GSA" => Ok(Sentence::Gsa(parse_gsa(fields)?)),
        _ => Ok(Sentence::Unknown),
    }
}

/// Drops any trailing `\r`/`\n` bytes left by the caller's framing.
fn strip_line_ending(line: &[u8]) -> &[u8] {
    let mut end = line.len();
    while end > 0 && matches!(line[end - 1], b'\r' | b'\n') {
        end -= 1;
    }
    &line[..end]
}
