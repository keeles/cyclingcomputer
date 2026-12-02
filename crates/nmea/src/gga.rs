use crate::{
    NmeaError,
    parse::{
        parse_coord, parse_decimal_to_int, parse_decimal_to_uint, parse_u8, parse_u32, parse_utc_ms,
    },
};

#[derive(Debug)]
pub struct Gga {
    utc_ms: Option<u32>,
    lat_e7: Option<i32>,
    lon_e7: Option<i32>,
    gps_qual: Option<u32>,
    sv_in_use: Option<u8>,
    hdop_x100: Option<u32>,
    altitude_m_x100: Option<i32>,
    geoid_sep_m_x100: Option<i32>,
}

impl Gga {
    fn empty() -> Self {
        Gga {
            utc_ms: None,
            lat_e7: None,
            lon_e7: None,
            gps_qual: None,
            sv_in_use: None,
            hdop_x100: None,
            altitude_m_x100: None,
            geoid_sep_m_x100: None,
        }
    }

    pub fn utc_ms(&self) -> Option<u32> {
        self.utc_ms
    }

    pub fn lat_e7(&self) -> Option<i32> {
        self.lat_e7
    }

    pub fn lon_e7(&self) -> Option<i32> {
        self.lon_e7
    }

    pub fn gps_qual(&self) -> Option<u32> {
        self.gps_qual
    }

    pub fn sv_in_use(&self) -> Option<u8> {
        self.sv_in_use
    }

    pub fn hdop_x100(&self) -> Option<u32> {
        self.hdop_x100
    }

    pub fn altitude_m_x100(&self) -> Option<i32> {
        self.altitude_m_x100
    }

    pub fn geoid_sep_m_x100(&self) -> Option<i32> {
        self.geoid_sep_m_x100
    }
}

pub(crate) fn parse_gga(line: &[u8]) -> Result<Gga, NmeaError> {
    let mut gga_data = Gga::empty();

    for (col, field) in line.split(|&b| b == b',').enumerate() {
        if field.is_empty() {
            continue;
        }

        match col {
            0 => {
                gga_data.utc_ms = Some(parse_utc_ms(field)?);
            }
            1 => {
                gga_data.lat_e7 = Some(parse_coord(field)?);
            }
            2 => match field.first() {
                Some(b'N') => {}
                Some(b'S') => gga_data.lat_e7 = gga_data.lat_e7.map(|lat| -lat),
                None => {} // empty when there's no fix
                _ => return Err(NmeaError::InvalidValue),
            },
            3 => {
                gga_data.lon_e7 = Some(parse_coord(field)?);
            }
            4 => match field.first() {
                Some(b'E') => {}
                Some(b'W') => gga_data.lon_e7 = gga_data.lon_e7.map(|lon| -lon),
                None => {}
                _ => return Err(NmeaError::InvalidValue),
            },
            5 => {
                gga_data.gps_qual = Some(parse_u32(field).ok_or(NmeaError::InvalidValue)?);
            }
            6 => {
                gga_data.sv_in_use = Some(parse_u8(field).ok_or(NmeaError::InvalidValue)?);
            }
            7 => {
                gga_data.hdop_x100 = Some(parse_decimal_to_uint(field, 2)?);
            }
            8 => {
                gga_data.altitude_m_x100 = Some(parse_decimal_to_int(field, 2)?);
            }
            10 => {
                gga_data.geoid_sep_m_x100 = Some(parse_decimal_to_int(field, 2)?);
            }
            _ => continue,
        }
    }

    Ok(gga_data)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fields after the sentence ID, i.e. what follows "$GPGGA,"
    const GOOD: &[u8] = b"123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,";

    fn near(actual: i32, expected: i32) {
        assert!(
            (actual - expected).abs() <= 1,
            "expected ~{expected}, got {actual}"
        );
    }

    #[test]
    fn parses_canonical_sentence() {
        let g = parse_gga(GOOD).unwrap();
        assert_eq!(g.utc_ms, Some(45_319_000));
        near(g.lat_e7.unwrap(), 481_173_000);
        near(g.lon_e7.unwrap(), 115_166_667);
        assert_eq!(g.gps_qual, Some(1));
        assert_eq!(g.sv_in_use, Some(8));
        assert_eq!(g.hdop_x100, Some(90));
        assert_eq!(g.altitude_m_x100, Some(54_540));
        assert_eq!(g.geoid_sep_m_x100, Some(4_690));
    }

    #[test]
    fn southern_and_western_hemispheres_are_negative() {
        let g = parse_gga(b"123519,4807.038,S,01131.000,W,1,08,0.9,545.4,M,46.9,M,,").unwrap();
        near(g.lat_e7.unwrap(), -481_173_000);
        near(g.lon_e7.unwrap(), -115_166_667);
    }

    #[test]
    fn fractional_seconds_in_time() {
        let g = parse_gga(b"123519.500,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,").unwrap();
        assert_eq!(g.utc_ms, Some(45_319_500));
    }

    #[test]
    fn no_fix_sentence_parses_with_absent_lat_lon() {
        let g = parse_gga(b"123519,,,,,0,00,,,M,,M,,").unwrap();
        assert_eq!(g.utc_ms, Some(45_319_000));
        assert_eq!(g.gps_qual, Some(0));
        assert_eq!(g.sv_in_use, Some(0));
        assert_eq!(g.lat_e7, None);
        assert_eq!(g.lon_e7, None);
    }

    #[test]
    fn fully_empty_fields_do_not_error() {
        assert!(parse_gga(b",,,,,,,,,,,,,").is_ok());
    }

    #[test]
    fn negative_geoid_separation() {
        let g = parse_gga(b"123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,-34.0,M,,").unwrap();
        assert_eq!(g.geoid_sep_m_x100, Some(-3_400));
    }

    #[test]
    fn poor_signal_hdop() {
        let g = parse_gga(b"123519,4807.038,N,01131.000,E,1,03,99.99,545.4,M,46.9,M,,").unwrap();
        assert_eq!(g.hdop_x100, Some(9_999));
    }

    #[test]
    fn invalid_hemisphere_is_an_error() {
        let r = parse_gga(b"123519,4807.038,X,01131.000,E,1,08,0.9,545.4,M,46.9,M,,");
        assert!(matches!(r, Err(NmeaError::InvalidValue)));
    }

    #[test]
    fn non_numeric_quality_is_an_error() {
        let r = parse_gga(b"123519,4807.038,N,01131.000,E,x,08,0.9,545.4,M,46.9,M,,");
        assert!(matches!(r, Err(NmeaError::InvalidValue)));
    }

    #[test]
    fn non_numeric_satellite_count_is_an_error() {
        let r = parse_gga(b"123519,4807.038,N,01131.000,E,1,xx,0.9,545.4,M,46.9,M,,");
        assert!(matches!(r, Err(NmeaError::InvalidValue)));
    }

    #[test]
    fn extra_trailing_fields_are_ignored() {
        let line = [GOOD, &b",extra,fields"[..]].concat();
        assert!(parse_gga(&line).is_ok());
    }

    // ---- robustness: these only assert "does not panic" ----

    #[test]
    fn truncated_input_never_panics() {
        for end in 0..=GOOD.len() {
            let _ = parse_gga(&GOOD[..end]);
        }
    }

    #[test]
    fn garbage_never_panics() {
        for input in [
            &b""[..],
            b",",
            b",,,,",
            b"\xff\xfe,\x00,,",
            b"-,-,-,-,-,-,-,-,-,-,-,-",
            b"1234567890123456789012345678901234567890",
        ] {
            let _ = parse_gga(input);
        }
    }

    #[test]
    fn overflowing_numbers_do_not_panic() {
        // Debug builds panic on integer overflow, so this catches unchecked math.
        let big: &[u8] = b"99999999999999999999";
        let empty: &[u8] = b"";
        for col in 0..14 {
            let mut fields: Vec<&[u8]> = vec![empty; 14];
            fields[col] = big;
            let line = fields.join(&b',');
            let _ = parse_gga(&line);
        }
    }

    #[test]
    fn negative_altitude_near_sea_level() {
        let g = parse_gga(b"123519,4807.038,N,01131.000,E,1,08,0.9,-2.1,M,46.9,M,,").unwrap();
        assert_eq!(g.altitude_m_x100, Some(-210));
    }
}
