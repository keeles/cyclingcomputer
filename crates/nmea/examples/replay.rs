use nmea::NmeaParser;

fn main() {
    let raw: &[u8] = include_bytes!("../tests/data/sample.nmea");

    // cargo run --example replay -- 7   (feed in 7-byte chunks)
    let chunk_size: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(raw.len());

    let mut parser = NmeaParser::new();
    let (mut ok, mut err) = (0, 0);

    for chunk in raw.chunks(chunk_size) {
        for &b in chunk {
            match parser.feed(b) {
                None => {}
                Some(Ok(s)) => {
                    ok += 1;
                    println!("OK    {s:?}");
                }
                Some(Err(e)) => {
                    err += 1;
                    println!("ERR   {e:?}");
                }
            }
        }
    }

    println!("--- {ok} parsed, {err} errors");
}
