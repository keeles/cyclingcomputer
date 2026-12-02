# NMEA parsing library for ESP32-C6

A `no_std`, zero-dependency NMEA 0183 parser for an ESP32-C6 cycling computer.
Feed it raw UART bytes; it returns owned, fixed-point values. No allocation, no
floats, no HAL or async runtime dependency.

## Supported sentences

| Type  | Data                                                                                    |
| ----- | --------------------------------------------------------------------------------------- |
| `RMC` | UTC time, status, latitude/longitude, speed, course, date                               |
| `GGA` | UTC time, latitude/longitude, fix quality, satellites, HDOP, altitude, geoid separation |
| `GSA` | mode, fix type, 12 PRNs, PDOP/HDOP/VDOP                                                 |

Talker IDs may be `GP`, `GN`, `GL`, etc.; dispatch uses the three characters
after the talker. Unsupported, proprietary, or malformed sentence types return
`Ok(Sentence::Unknown)` — they are not errors.

Prototype scope is deliberately limited to these three sentence types.

## Use

```rust
use nmea::{NmeaParser, Sentence};

fn feed_uart(uart_bytes: &[u8]) {
    let mut parser = NmeaParser::new();

    for &byte in uart_bytes {
        match parser.feed(byte) {
            // No complete line yet.
            None => {}

            Some(Ok(Sentence::Rmc(rmc))) => {
                // Option<T>: None means the receiver sent an empty field.
                // rmc.utc_ms(), rmc.status(), rmc.lat_e7(), rmc.lon_e7(),
                // rmc.sog_mms(), rmc.angle_mdeg(), rmc.date()
            }

            Some(Ok(Sentence::Gga(gga))) => {
                // gga.utc_ms(), gga.lat_e7(), gga.lon_e7(), gga.gps_qual(),
                // gga.sv_in_use(), gga.hdop_x100(), gga.altitude_m_x100(),
                // gga.geoid_sep_m_x100()
            }

            Some(Ok(Sentence::Gsa(gsa))) => {
                // gsa.mode(), gsa.fix_type(), gsa.prns(),
                // gsa.pdop_x100(), gsa.hdop_x100(), gsa.vdop_x100()
            }

            // Unsupported or proprietary sentence; ignore it.
            Some(Ok(Sentence::Unknown)) => {}

            // Bad framing, checksum, or field. The stream keeps going.
            Some(Err(_error)) => {}
        }
    }
}
```

`feed` returns `None` until a full line has arrived, then one `Result`.
`NmeaParser::reset()` clears a partially assembled line.

### Parsing an already-complete line

If your code already frames lines, use `parse_full_sentence` directly. A
trailing `\r\n`, `\n`, or `\r` is optional:

```rust
use nmea::parse_full_sentence;

let line = b"$GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W*6A\r\n";
let sentence = parse_full_sentence(line);
```

## Units and representation

| Field                                       | Representation                                              |
| ------------------------------------------- | ----------------------------------------------------------- |
| `utc_ms`                                    | milliseconds since UTC midnight                             |
| `lat_e7`, `lon_e7`                          | degrees × 10^7; south/west negative                         |
| `sog_mms`                                   | mm/s                                                        |
| `angle_mdeg`                                | millidegrees                                                |
| `hdop_x100`, `pdop_x100`, `vdop_x100`       | DOP × 100                                                   |
| `altitude_m_x100`, `geoid_sep_m_x100`       | metres × 100; below sea level negative                      |
| `Date::year`                                | raw two-digit year (`26` = 2026; no century pivot)          |
| `gps_qual`                                  | raw GGA quality indicator (0 = no fix)                      |
| `sv_in_use`                                 | satellites in use                                           |
| `prns`                                      | 12 slots; `None` when the slot is empty                     |

All optional fields are `Option<T>`, so a real zero and an unavailable field are
distinct.

## Errors

`NmeaError` covers:

- framing/checksum: `MissingDollar`, `MissingChecksum`, `BadChecksumHex`,
  `ChecksumMismatch`, `LineTooLong`
- fields: `InvalidCoordinate`, `InvalidSpeed`, `InvalidNumber`, `InvalidCourse`,
  `InvalidTime`, `InvalidDate`, `InvalidValue`

A bad sentence is reported once and does not poison the next one.

## Limitations

Intentionally outside this crate:

- merging RMC/GGA/GSA into a “latest valid fix,” validity rules, and staleness
- UART/async runtime, display, storage, and trip statistics
- UBX and other proprietary protocols

## Build and test

```sh
cargo build      # no_std check
cargo test       # unit and integration tests
cargo run --example replay
```

ESP32-C6 target check:

```sh
rustup target add riscv32imac-unknown-none-elf
cargo build --target riscv32imac-unknown-none-elf
```
