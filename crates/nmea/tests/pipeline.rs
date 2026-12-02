use nmea::NmeaParser;

const RMC: &[u8] = b"$GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W*6A";

#[test]
fn parser_accepts_a_valid_sentence() {
    let mut parser = NmeaParser::new();
    let mut stream = Vec::from(RMC);
    stream.extend_from_slice(b"\r\n");
    let mut results = Vec::new();
    for &b in &stream {
        if let Some(result) = parser.feed(b) {
            results.push(result.is_ok());
        }
    }
    assert_eq!(results, vec![true]);
}
