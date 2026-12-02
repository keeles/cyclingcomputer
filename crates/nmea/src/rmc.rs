use crate::{
    NmeaError,
    date::Date,
    parse::{parse_coord, parse_date, parse_decimal_to_uint, parse_speed_mms, parse_utc_ms},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RmcStatus {
    Active,
    Void,
}

#[derive(Debug)]
pub struct Rmc {
    utc_ms: Option<u32>,
    status: Option<RmcStatus>,
    lat_e7: Option<i32>,
    lon_e7: Option<i32>,
    sog_mms: Option<u32>,
    angle_mdeg: Option<u32>,
    date: Option<Date>,
}

impl Rmc {
    fn empty() -> Self {
        Rmc {
            utc_ms: None,
            status: None,
            lat_e7: None,
            lon_e7: None,
            sog_mms: None,
            angle_mdeg: None,
            date: None,
        }
    }

    pub fn utc_ms(&self) -> Option<u32> {
        self.utc_ms
    }

    pub fn status(&self) -> Option<RmcStatus> {
        self.status
    }

    pub fn lat_e7(&self) -> Option<i32> {
        self.lat_e7
    }

    pub fn lon_e7(&self) -> Option<i32> {
        self.lon_e7
    }

    pub fn sog_mms(&self) -> Option<u32> {
        self.sog_mms
    }

    pub fn angle_mdeg(&self) -> Option<u32> {
        self.angle_mdeg
    }

    pub fn date(&self) -> Option<Date> {
        self.date
    }
}

pub(crate) fn parse_rmc(line: &[u8]) -> Result<Rmc, NmeaError> {
    let mut rmc_data = Rmc::empty();

    for (col, field) in line.split(|&b| b == b',').enumerate() {
        if field.is_empty() {
            continue;
        }

        match col {
            0 => {
                rmc_data.utc_ms = Some(parse_utc_ms(field)?);
            }
            1 => {
                rmc_data.status = Some(if field.first() == Some(&b'A') {
                    RmcStatus::Active
                } else {
                    RmcStatus::Void
                });
            }
            2 => {
                rmc_data.lat_e7 = Some(parse_coord(field)?);
            }
            3 => match field.first() {
                Some(b'N') => {}
                Some(b'S') => rmc_data.lat_e7 = rmc_data.lat_e7.map(|lat| -lat),
                None => {} // empty when there's no fix
                _ => return Err(NmeaError::InvalidValue),
            },
            4 => {
                rmc_data.lon_e7 = Some(parse_coord(field)?);
            }
            5 => match field.first() {
                Some(b'E') => {}
                Some(b'W') => rmc_data.lon_e7 = rmc_data.lon_e7.map(|lon| -lon),
                None => {}
                _ => return Err(NmeaError::InvalidValue),
            },
            6 => {
                rmc_data.sog_mms = Some(parse_speed_mms(field)?);
            }
            7 => {
                let angle = parse_decimal_to_uint(field, 3)?;
                if angle >= 360_000 {
                    return Err(NmeaError::InvalidCourse);
                }

                rmc_data.angle_mdeg = Some(angle);
            }
            8 => {
                let (day, month, year) = parse_date(field)?;
                rmc_data.date = Some(Date::new(day, month, year)?);
            }
            _ => continue,
        }
    }

    Ok(rmc_data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rmc_full_sentence_north_east() {
        let rmc = parse_rmc(b",A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W").unwrap();
        assert_eq!(rmc.status, Some(RmcStatus::Active));
        assert_eq!(rmc.lat_e7, Some(481_173_000));
        assert_eq!(rmc.lon_e7, Some(115_166_667));
        assert_eq!(rmc.sog_mms, Some(11_524));
    }

    #[test]
    fn rmc_south_west_are_negative() {
        let rmc = parse_rmc(b",A,3351.000,S,15112.000,W,000.0").unwrap();
        assert_eq!(rmc.lat_e7, Some(-338_500_000));
        assert_eq!(rmc.lon_e7, Some(-1_512_000_000));
        assert_eq!(rmc.sog_mms, Some(0));
    }

    #[test]
    fn rmc_south_east_mixed() {
        let rmc = parse_rmc(b",A,3351.000,S,15112.000,E,0.0").unwrap();
        assert_eq!(rmc.lat_e7, Some(-338_500_000));
        assert_eq!(rmc.lon_e7, Some(1_512_000_000));
    }

    #[test]
    fn rmc_no_fix_leaves_defaults() {
        let rmc = parse_rmc(b",V,,,,,,,,,").unwrap();
        assert_eq!(rmc.status, Some(RmcStatus::Void));
        assert_eq!(rmc.lat_e7, None);
        assert_eq!(rmc.lon_e7, None);
        assert_eq!(rmc.sog_mms, None);
    }

    #[test]
    fn rmc_unknown_status_is_void() {
        let rmc = parse_rmc(b",X,").unwrap();
        assert_eq!(rmc.status, Some(RmcStatus::Void));
    }

    #[test]
    fn rmc_invalid_hemisphere_is_error() {
        let r = parse_rmc(b",A,4807.038,Q,01131.000,E,0.0");
        assert!(matches!(r, Err(NmeaError::InvalidValue)));
        let r = parse_rmc(b",A,4807.038,N,01131.000,Q,0.0");
        assert!(matches!(r, Err(NmeaError::InvalidValue)));
    }

    #[test]
    fn rmc_bad_coord_or_speed_is_error() {
        assert!(parse_rmc(b",A,48a7.038,N,01131.000,E,0.0").is_err());
        assert!(parse_rmc(b",A,4807.038,N,01131.000,E,fast").is_err());
    }

    #[test]
    fn rmc_full_sentence_every_field() {
        let rmc =
            parse_rmc(b"123519.00,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W").unwrap();
        assert_eq!(rmc.utc_ms, Some(45_319_000));
        assert_eq!(rmc.status, Some(RmcStatus::Active));
        assert_eq!(rmc.lat_e7, Some(481_173_000));
        assert_eq!(rmc.lon_e7, Some(115_166_667));
        assert_eq!(rmc.sog_mms, Some(11_524));
        assert_eq!(rmc.angle_mdeg, Some(84_400));
        assert_eq!(rmc.date, Some(Date::new(23, 3, 94).unwrap()));
    }

    #[test]
    fn rmc_empty_course_does_not_shift_columns() {
        let rmc = parse_rmc(b",A,4807.038,N,01131.000,E,022.4,,230394").unwrap();
        assert_eq!(rmc.angle_mdeg, None);
        assert_eq!(rmc.sog_mms, Some(11_524));
        assert_eq!(rmc.date, Some(Date::new(23, 3, 94).unwrap()));
    }

    #[test]
    fn rmc_course_alone() {
        let rmc = parse_rmc(b",A,,,,,,084.4").unwrap();
        assert_eq!(rmc.angle_mdeg, Some(84_400));
    }

    #[test]
    fn rmc_date_alone() {
        let rmc = parse_rmc(b",,,,,,,,230394").unwrap();
        assert_eq!(rmc.date, Some(Date::new(23, 3, 94).unwrap()));
    }

    #[test]
    fn rmc_no_date_leaves_default_date() {
        let rmc = parse_rmc(b",A,4807.038,N,01131.000,E,022.4,084.4").unwrap();
        assert_eq!(rmc.date, None);
    }

    #[test]
    fn rmc_bad_date_is_error() {
        let bad: &[&[u8]] = &[
            b",,,,,,,,000194", // day 0
            b",,,,,,,,230094", // month 0
            b",,,,,,,,231394", // month 13
            b",,,,,,,,320194", // day 32
            b",,,,,,,,2303",   // wrong length
            b",,,,,,,,23a394", // non-digit
        ];
        for &input in bad {
            assert!(
                parse_rmc(input).is_err(),
                "input {:?}",
                core::str::from_utf8(input)
            );
        }
    }

    #[test]
    fn rmc_bad_time_is_error() {
        assert!(parse_rmc(b"246000,A").is_err());
        assert!(parse_rmc(b"12ab19.00,A").is_err());
    }

    #[test]
    fn rmc_course_out_of_range_is_error() {
        assert!(parse_rmc(b",A,,,,,,360.5").is_err());
        assert!(parse_rmc(b",A,,,,,,999.9").is_err());
    }
}
