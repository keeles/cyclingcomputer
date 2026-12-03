# Roadmap

High-level plan for the bike computer. Each phase ends with something that visibly works. Phases are ordered, but phases 2 and 3 (which need no hardware) can run in parallel with waiting on parts.

Legend: `[x]` done, `[ ]` to do.

## Phase 0: Foundations

- [x] Cargo workspace set up, parser in `crates/nmea`
- [x] README and ROADMAP
- [ ] Optional: CI that runs `cargo test`, `clippy`, `fmt`, and the `no_std` target build

## Phase 1: NMEA parser

- [x] Streaming line assembler
- [x] Checksum verification
- [x] RMC, GGA and GSA parsing, with integer fixed-point fields
- [x] Public API that takes a byte stream and returns typed sentences
- [x] Verify it builds for `riscv32imac-unknown-none-elf` (proves it's `no_std`)
- [x] Robustness tests: random bytes, truncated and overflowing numbers never panic
- [ ] Regression tests from real PA1010D output (once the hardware arrives)

**Done when:** it builds for the C6 target and passes replay tests on real GPS logs.

## Phase 2: GPS state aggregator

- [x] `GpsState` snapshot with `Option` fields (unknown is not the same as zero)
- [x] `apply(sentence, now_ms)` merges RMC, GGA and GSA
- [x] Fix acquired, fix lost, and invalid sentences handled correctly
- [x] Staleness check, with `u32` millisecond wraparound handled
- [ ] Detect a completed fix epoch (the trigger for recording one point per second)
- [ ] Decide how multiple GSA sentences per cycle are merged

**Done when:** replaying a recorded NMEA log produces a correct, sensible `GpsState` over time.

## Phase 3: Desktop simulator

- [ ] `sim` binary that replays an NMEA file through parser and aggregator
- [ ] Print state once per second
- [ ] Later: draw the UI to a window with the embedded-graphics simulator, so screens can be built without hardware

**Done when:** you can develop and debug logic and UI entirely on a laptop.

## Phase 4: Firmware bring-up

- [ ] Generate the ESP32-C6 project (`esp-generate`) with its own target and runner config
- [ ] Depend on `crates/nmea` by path
- [ ] Flash a blink and log over USB (`espflash`)
- [ ] Choose an execution model: a single polling loop first, with a plan to move to Embassy tasks when BLE is added

**Done when:** your code runs on the board and you can read its logs.

## Phase 5: GPS on hardware

- [ ] Read the PA1010D over I2C
- [ ] Feed bytes into the parser and log the parsed sentences
- [ ] Handle the module's idle and filler bytes
- [ ] Log raw output to a file for use as regression test data
- [ ] Optional: send configuration commands (update rate, sentence selection)

**Done when:** satellites in, structs out, on the real device.

## Phase 6: Display

- [ ] SPI driver for the Sharp Memory LCD (active-high chip select, LSB-first bit order, periodic VCOM toggle)
- [ ] 1-bit framebuffer in RAM and a flush routine
- [ ] Draw pixels, then text with a bitmap font
- [ ] Show live GPS values

**Done when:** speed, time and position are readable on the screen.

## Phase 7: UI and input

- [ ] Button handling with debouncing, as a testable state machine
- [ ] Screen model: a main ride screen, plus a few pages (time, distance, altitude, GPS status)
- [ ] Start, stop and lap controls
- [ ] Battery level indicator, if the board supports reading it

**Done when:** the device is usable without a laptop attached.

## Phase 8: Ride recording

- [ ] Track point format and per-second recording
- [ ] Distance (haversine), moving time, average and max speed, elevation gain
- [ ] Storage: internal flash log, or add an SD card breakout
- [ ] GPX export (FIT later)
- [ ] Auto-pause and resume

**Done when:** a ride can be recorded and exported, then opened in a mapping tool.

## Phase 9: BLE sensors

- [ ] Check the current state of the BLE crates and pin versions (APIs are still changing)
- [ ] Scan for and connect to a heart rate strap
- [ ] Parse Heart Rate Measurement packets
- [ ] Cycling Speed and Cadence service
- [ ] Optional: Cycling Power service
- [ ] Record sensor data alongside track points

**Done when:** live heart rate shows on screen and is saved with the ride.

## Phase 10: Power and packaging

- [ ] Measure real current draw and estimate battery life
- [ ] Use sleep modes where possible
- [ ] Low-battery behavior and safe shutdown
- [ ] Enclosure and handlebar mount
- [ ] Sealed switches and weatherproofing

**Done when:** it survives a real ride in real conditions.

## Stretch ideas

- Barometer for better elevation data
- Laps and intervals
- Breadcrumb navigation from a loaded GPX track
- Over-the-air firmware updates
- Phone sync of rides

## Open decisions

- Polling loop versus Embassy tasks, and when to switch
- Display driver: adapt an existing crate for the 168x144 panel, or write one
- Where rides are stored, and in what format
- Whether `GpsState` stays in `nmea` or becomes its own crate

## Known risks

- BLE support in Rust on the ESP32-C6 is young, so expect API churn. The fallback is ESP-IDF in C for the radio part.
- GPS performance depends on the antenna and mounting. Plan to test outdoors and on a bike.
- Battery life depends on measured power draw, not estimates.
