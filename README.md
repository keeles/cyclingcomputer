# Cycling Computer

A DIY cycling computer written in Rust for the ESP32-C6. The goal is a small, low-power, sunlight-readable device that records rides from GPS, shows live stats, and (eventually) talks to BLE sensors like a heart rate strap.

This is a learning project: the main purpose is to understand systems-level programming by building something real, from byte-level protocol parsing up to hardware drivers.

> Status: early development. The NMEA parser works; firmware bring-up is next. See [ROADMAP.md](ROADMAP.md).

## Hardware

| Part | Notes |
|------|-------|
| Adafruit ESP32-C6 Feather (STEMMA QT) | Main board, RISC-V, BLE 5, LiPo charger |
| Adafruit Mini GPS PA1010D (STEMMA QT) | GNSS over I2C, built-in antenna |
| Adafruit 1.3" 168x144 Sharp Memory Display (#3502) | 1-bit, low power, readable in sunlight, SPI |
| Tactile buttons | Start/stop, lap, page, back |
| 3.7 V LiPo with JST-PH connector | About 1200 mAh to start |
| Breadboard and jumper wires | Prototyping |

## Repository layout

```
.
├── Cargo.toml          # workspace root
├── crates/
│   ├── nmea/           # NMEA 0183 parser (no_std)
│   └── gps-state/      # GPS state aggregation (no_std, work in progress)
├── firmware/           # ESP32-C6 binary: hardware drivers and main loop
├── AGENTS.md
├── README.md
└── ROADMAP.md
```

More crates (UI, ride recording) will be added under `crates/` as they're needed.

### Design principles

- **Logic and hardware are separate.** Crates under `crates/` never touch hardware, so they build and test on a laptop. Only `firmware/` knows about I2C, SPI, GPIO and BLE.
- **`no_std` where it counts.** Library crates avoid `std` and the heap so they can run on the microcontroller unchanged.
- **Integer fixed-point, no floats.** The C6 has no hardware floating-point unit, so values are stored as scaled integers. Latitude and longitude are degrees x 10^7, speed is mm/s, and DOP values are x100.
- **Never panic on bad input.** Parsers return errors for malformed data; a panic in firmware means a reboot.
- **Time is a parameter.** Code that needs "now" takes it as an argument, which keeps it deterministic and testable.

## Crates

### `nmea`

A streaming NMEA 0183 parser. Feed it bytes as they arrive from the GPS, and it returns typed sentences.

Supported sentences:

- **RMC**: time, status, position, speed, course, date
- **GGA**: time, position, fix quality, satellites, HDOP, altitude, geoid separation
- **GSA**: fix mode and type, PDOP, HDOP, VDOP

It verifies checksums, tolerates garbage and filler bytes between sentences, and handles input split across arbitrary chunk boundaries.

<!-- TODO: add a short usage example once the public API settles -->

## Building and testing

Run the library tests from the workspace root:

```sh
cargo test                # all workspace members
cargo test -p nmea        # just the parser
cargo clippy
cargo fmt
```

Check that the parser really is `no_std` by building it for the ESP32-C6's architecture:

```sh
rustup target add riscv32imac-unknown-none-elf
cargo build -p nmea --target riscv32imac-unknown-none-elf
```

### Firmware

`firmware/` is excluded from the workspace because it builds for a different target and has its own `.cargo/config.toml`. It targets `riscv32imac-unknown-none-elf` and uses `esp-hal`.

```sh
rustup target add riscv32imac-unknown-none-elf
cd firmware
cargo build     # debug firmware binary
cargo run       # flash and monitor; requires espflash
```

Install the flasher with `cargo install espflash`.

## License

MIT

Copyright (C) 2026 Kyle Eeles
