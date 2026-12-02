#[derive(Debug, PartialEq, Eq)]
pub enum NmeaError {
    MissingDollar,
    MissingChecksum,
    BadChecksumHex,
    ChecksumMismatch,
    LineTooLong,
    InvalidCoordinate,
    InvalidSpeed,
    InvalidNumber,
    InvalidCourse,
    InvalidTime,
    InvalidDate,
    InvalidValue,
}
