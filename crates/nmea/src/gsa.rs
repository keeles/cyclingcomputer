use crate::{
    NmeaError,
    parse::{parse_decimal_to_uint, parse_u32},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GsaMode {
    Manual,
    Automatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixType {
    None,
    TwoD,
    ThreeD,
}

#[derive(Debug)]
pub struct Gsa {
    mode: Option<GsaMode>,
    fix_type: Option<FixType>,
    prns: [Option<u32>; 12],
    pdop_x100: Option<u32>,
    hdop_x100: Option<u32>,
    vdop_x100: Option<u32>,
}

impl Gsa {
    fn empty() -> Self {
        Gsa {
            mode: None,
            fix_type: None,
            prns: [None; 12],
            pdop_x100: None,
            hdop_x100: None,
            vdop_x100: None,
        }
    }

    pub fn mode(&self) -> Option<GsaMode> {
        self.mode
    }

    pub fn fix_type(&self) -> Option<FixType> {
        self.fix_type
    }

    pub fn prns(&self) -> &[Option<u32>] {
        &self.prns
    }

    pub fn pdop_x100(&self) -> Option<u32> {
        self.pdop_x100
    }

    pub fn hdop_x100(&self) -> Option<u32> {
        self.hdop_x100
    }

    pub fn vdop_x100(&self) -> Option<u32> {
        self.vdop_x100
    }
}

pub(crate) fn parse_gsa(line: &[u8]) -> Result<Gsa, NmeaError> {
    let mut gsa_data = Gsa::empty();

    for (col, field) in line.split(|&b| b == b',').enumerate() {
        if field.is_empty() {
            continue;
        }

        match col {
            0 => {
                gsa_data.mode = Some(if field.first() == Some(&b'A') {
                    GsaMode::Automatic
                } else {
                    GsaMode::Manual
                });
            }
            1 => {
                gsa_data.fix_type = Some(if field.first() == Some(&b'2') {
                    FixType::TwoD
                } else if field.first() == Some(&b'3') {
                    FixType::ThreeD
                } else {
                    FixType::None
                });
            }
            2..=13 => {
                let idx = col - 2;
                gsa_data.prns[idx] = Some(parse_u32(field).ok_or(NmeaError::InvalidValue)?);
            }
            14 => {
                gsa_data.pdop_x100 = Some(parse_decimal_to_uint(field, 2)?);
            }
            15 => {
                gsa_data.hdop_x100 = Some(parse_decimal_to_uint(field, 2)?);
            }
            16 => {
                gsa_data.vdop_x100 = Some(parse_decimal_to_uint(field, 2)?);
            }
            _ => continue,
        }
    }

    Ok(gsa_data)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fields after the sentence ID, i.e. what follows "$GPGSA,"
    const GOOD: &[u8] = b"A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1";

    /// Builds "mode,fix,<12 satellite fields>,pdop,hdop,vdop".
    fn gsa(mode: &str, fix: &str, prns: &[&str], pdop: &str, hdop: &str, vdop: &str) -> Vec<u8> {
        let mut fields: Vec<&str> = vec![mode, fix];
        for i in 0..12 {
            fields.push(prns.get(i).copied().unwrap_or(""));
        }
        fields.extend([pdop, hdop, vdop]);
        fields.join(",").into_bytes()
    }

    #[test]
    fn parses_canonical_sentence() {
        let g = parse_gsa(GOOD).unwrap();
        assert_eq!(g.mode, Some(GsaMode::Automatic));
        assert_eq!(g.fix_type, Some(FixType::ThreeD));
        assert_eq!(g.pdop_x100, Some(250));
        assert_eq!(g.hdop_x100, Some(130));
        assert_eq!(g.vdop_x100, Some(210));
        assert_eq!(g.prns[0], Some(4));
        assert_eq!(g.prns[3], Some(9));
        assert_eq!(g.prns[7], Some(24));
        assert_eq!(g.prns[11], None);
    }

    #[test]
    fn manual_mode_and_2d_fix() {
        let line = gsa("M", "2", &["04", "05", "06"], "3.2", "2.0", "2.5");
        let g = parse_gsa(&line).unwrap();
        assert_eq!(g.mode, Some(GsaMode::Manual));
        assert_eq!(g.fix_type, Some(FixType::TwoD));
        assert_eq!(g.pdop_x100, Some(320));
        assert_eq!(g.hdop_x100, Some(200));
        assert_eq!(g.vdop_x100, Some(250));
    }

    #[test]
    fn no_fix_reports_none_and_99_99() {
        let line = gsa("A", "1", &[], "99.99", "99.99", "99.99");
        let g = parse_gsa(&line).unwrap();
        assert_eq!(g.fix_type, Some(FixType::None));
        assert_eq!(g.pdop_x100, Some(9_999));
        assert_eq!(g.hdop_x100, Some(9_999));
        assert_eq!(g.vdop_x100, Some(9_999));
    }

    #[test]
    fn empty_dops_are_absent() {
        let line = gsa("A", "1", &[], "", "", "");
        let g = parse_gsa(&line).unwrap();
        assert_eq!(g.pdop_x100, None);
        assert_eq!(g.hdop_x100, None);
        assert_eq!(g.vdop_x100, None);
    }

    #[test]
    fn twelve_satellites_do_not_leak_into_dops() {
        let prns = [
            "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12",
        ];
        let line = gsa("A", "3", &prns, "1.0", "0.8", "0.6");
        let g = parse_gsa(&line).unwrap();
        assert_eq!(g.pdop_x100, Some(100));
        assert_eq!(g.hdop_x100, Some(80));
        assert_eq!(g.vdop_x100, Some(60));
    }

    #[test]
    fn trailing_system_id_is_ignored() {
        let mut line = gsa("A", "3", &["04", "05"], "2.5", "1.3", "2.1");
        line.extend_from_slice(b",1");
        let g = parse_gsa(&line).unwrap();
        assert_eq!(g.vdop_x100, Some(210));
    }

    #[test]
    fn unknown_fix_type_maps_to_none() {
        let line = gsa("A", "9", &[], "1.0", "1.0", "1.0");
        let g = parse_gsa(&line).unwrap();
        assert_eq!(g.fix_type, Some(FixType::None));
    }

    #[test]
    fn invalid_dop_is_an_error() {
        let line = gsa("A", "3", &["04"], "x.y", "1.3", "2.1");
        assert!(parse_gsa(&line).is_err());
    }

    // ---- robustness: these only assert "does not panic" ----

    #[test]
    fn truncated_input_never_panics() {
        for end in 0..=GOOD.len() {
            let _ = parse_gsa(&GOOD[..end]);
        }
    }

    #[test]
    fn garbage_never_panics() {
        for input in [
            &b""[..],
            b",",
            b",,,,",
            b"\xff\xfe,\x00,,",
            b"-,-,-,-,-,-,-,-,-,-,-,-,-,-,-,-",
        ] {
            let _ = parse_gsa(input);
        }
    }

    #[test]
    fn overflowing_numbers_do_not_panic() {
        let big: &[u8] = b"99999999999999999999";
        let empty: &[u8] = b"";
        for col in 0..18 {
            let mut fields: Vec<&[u8]> = vec![empty; 18];
            fields[col] = big;
            let line = fields.join(&b',');
            let _ = parse_gsa(&line);
        }
    }
}
