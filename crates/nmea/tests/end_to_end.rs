use nmea::{NmeaError, NmeaParser, Sentence, parse_full_sentence};

fn sentence(body: &str) -> Vec<u8> {
    let cs = body.bytes().fold(0u8, |a, b| a ^ b);
    format!("${body}*{cs:02X}\r\n").into_bytes()
}

fn run(bytes: &[u8], chunk: usize) -> Vec<Result<Sentence, NmeaError>> {
    let mut parser = NmeaParser::new();
    let mut out = Vec::new();
    for c in bytes.chunks(chunk) {
        for &b in c {
            if let Some(result) = parser.feed(b) {
                out.push(result);
            }
        }
    }
    out
}

#[test]
fn gsa_through_full_pipeline() {
    let data = sentence("GPGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1");
    for chunk in 1..=data.len() {
        let mut r = run(&data, chunk);
        assert_eq!(r.len(), 1, "chunk {chunk}");
        let Ok(Sentence::Gsa(g)) = r.remove(0) else {
            panic!("not a GSA at chunk {chunk}");
        };
        assert_eq!(g.prns()[0], Some(4));
        assert_eq!(g.prns()[3], Some(9));
        assert_eq!(g.prns()[7], Some(24));
        assert_eq!(g.prns()[11], None);
        assert_eq!(g.pdop_x100(), Some(250));
        assert_eq!(g.hdop_x100(), Some(130));
        assert_eq!(g.vdop_x100(), Some(210));
    }
}

#[test]
fn bad_checksum_does_not_poison_next_line() {
    let mut data = b"$GPGSA,A,3,04,,,,,,,,,,,,2.5,1.3,2.1*00\r\n".to_vec();
    data.extend(sentence("GPGSA,A,3,04,,,,,,,,,,,,2.5,1.3,2.1"));
    let r = run(&data, 5);
    assert_eq!(r.len(), 2);
    assert!(r[0].is_err());
    assert!(matches!(r[1], Ok(Sentence::Gsa(_))));
}

#[test]
fn overlong_line_reports_error_then_recovers() {
    let mut data = b"$GPGGA,".to_vec();
    data.extend_from_slice(&[b'A'; 100]);
    data.extend_from_slice(b"\r\n");
    data.extend(sentence("GPGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1"));

    let r = run(&data, 7);
    assert_eq!(r.len(), 2);
    assert!(matches!(r[0], Err(NmeaError::LineTooLong)));
    assert!(matches!(r[1], Ok(Sentence::Gsa(_))));
}

#[test]
fn unknown_sentence_is_not_an_error() {
    let r = run(&sentence("GPVTG,054.7,T,034.4,M,005.5,N,010.2,K"), 3);
    assert!(matches!(r[0], Ok(Sentence::Unknown)));
}

#[test]
fn proprietary_sentences_are_unknown() {
    // 4-char (u-blox), 5-char (Garmin), and 7-char (SiRF) prefixes.
    for body in [
        "PUBX,00,123519.00,4807.038,N,01131.000,E,545.4,G3,08,0.9,1.2,1.0",
        "PGRME,15.0,M,45.5,M,15.0,M",
        "PSRF100,1,9600,8,1,0",
    ] {
        assert!(
            matches!(parse_full_sentence(&sentence(body)), Ok(Sentence::Unknown)),
            "{body}"
        );
    }
}

#[test]
fn short_prefix_is_unknown_not_a_panic() {
    for body in ["", "G", "GP", "GPR"] {
        assert!(
            matches!(parse_full_sentence(&sentence(body)), Ok(Sentence::Unknown)),
            "{body}"
        );
    }
}

#[test]
fn line_endings_are_optional() {
    let body = "GPGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1";
    let with_crlf = sentence(body);
    let bare = &with_crlf[..with_crlf.len() - 2];

    assert!(matches!(parse_full_sentence(bare), Ok(Sentence::Gsa(_))));
    assert!(matches!(
        parse_full_sentence(&with_crlf),
        Ok(Sentence::Gsa(_))
    ));

    let mut lf_only = bare.to_vec();
    lf_only.push(b'\n');
    assert!(matches!(
        parse_full_sentence(&lf_only),
        Ok(Sentence::Gsa(_))
    ));

    let mut cr_only = bare.to_vec();
    cr_only.push(b'\r');
    assert!(matches!(
        parse_full_sentence(&cr_only),
        Ok(Sentence::Gsa(_))
    ));

    let mut repeated = bare.to_vec();
    repeated.extend_from_slice(b"\r\n\r\n");
    assert!(matches!(
        parse_full_sentence(&repeated),
        Ok(Sentence::Gsa(_))
    ));
}

#[test]
fn reset_discards_partial_sentence() {
    let mut parser = NmeaParser::new();
    for &b in b"$GPGSA,A,3,04" {
        assert!(parser.feed(b).is_none());
    }

    parser.reset();

    let data = sentence("GPGSA,A,3,04,,,,,,,,,,,,2.5,1.3,2.1");
    let mut results = Vec::new();
    for &b in &data {
        if let Some(result) = parser.feed(b) {
            results.push(result);
        }
    }

    assert_eq!(results.len(), 1);
    assert!(matches!(results[0], Ok(Sentence::Gsa(_))));
}
