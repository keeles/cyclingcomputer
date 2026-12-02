use crate::NmeaError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    day: u8,
    month: u8,
    year: u16,
}

impl Date {
    pub(crate) fn new(day: u8, month: u8, year: u16) -> Result<Date, NmeaError> {
        if day == 0 || day > 31 || month == 0 || month > 12 {
            return Err(NmeaError::InvalidDate);
        }

        Ok(Date { day, month, year })
    }

    pub fn day(&self) -> u8 {
        self.day
    }

    pub fn month(&self) -> u8 {
        self.month
    }

    pub fn year(&self) -> u16 {
        self.year
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_date;

    #[test]
    fn date_known_values() {
        // Year is the raw two-digit value; update these when you add a century pivot.
        let cases: &[(&[u8], (u8, u8, u16))] = &[
            (b"230394", (23, 3, 94)),
            (b"010100", (1, 1, 0)),
            (b"311299", (31, 12, 99)),
        ];
        for &(input, expected) in cases {
            assert_eq!(
                parse_date(input).unwrap(),
                expected,
                "input {:?}",
                core::str::from_utf8(input)
            );
        }
    }

    #[test]
    fn date_rejects_malformed() {
        let bad: &[&[u8]] = &[b"23039", b"2303944", b"", b"23a394", b"23-394"];
        for &input in bad {
            assert!(
                matches!(parse_date(input), Err(NmeaError::InvalidDate)),
                "input {:?}",
                core::str::from_utf8(input)
            );
        }
    }

    #[test]
    fn date_new_accepts_valid() {
        let d = Date::new(31, 12, 99).unwrap();
        assert_eq!((d.day, d.month, d.year), (31, 12, 99));
        assert!(Date::new(1, 1, 0).is_ok());
    }

    #[test]
    fn date_new_rejects_out_of_range() {
        for (day, month) in [(0, 1), (32, 1), (1, 0), (1, 13), (0, 0)] {
            assert!(
                matches!(Date::new(day, month, 24), Err(NmeaError::InvalidDate)),
                "day {day} month {month}"
            );
        }
    }
}
