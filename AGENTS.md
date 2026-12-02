# AGENTS.md

Repo-wide guide for the cycling computer: a Rust, `no_std`-first bike computer for the
ESP32-C6. `crates/nmea/AGENTS.md` adds crate-specific detail and takes precedence inside
that crate. If this file and the code disagree, the code wins — update this file when you
learn something durable.

## Layout

- `crates/` — pure logic. Must build and test on the host. No HAL, bus, BLE, clock, or UI deps.
  - `nmea` — streaming NMEA 0183 parser: bytes in, typed `Sentence`s out.
  - `gps-state` — merges RMC/GGA/GSA into a latest-fix snapshot.
- `firmware/` — the ESP32-C6 binary. The only place that touches I2C, SPI, GPIO, BLE, clocks,
  and any async runtime. It is excluded from the workspace because it targets a different
  architecture and carries its own `.cargo/config.toml`; build it from its own directory.
- Root `Cargo.toml` is the workspace: `members = ["crates/*"]`, `exclude = ["firmware"]`.
- Docs: `README.md` is public behavior, `ROADMAP.md` is the project plan, `AGENTS.md` files
  explain how to work. `crates/nmea/ROADMAP.md` is scratch planning.

## Non-negotiable rules

- **Logic and hardware stay separate.** If it needs a bus, pin, clock, or async runtime, it
  belongs in `firmware/`.
- **`crates/` are `no_std` and allocation-free.** Use `#![cfg_attr(not(test), no_std)]`,
  `core::`, fixed arrays, and stack buffers. No `Vec`, `String`, `format!`, or `println!`
  outside `#[cfg(test)]`.
- **`cargo test` compiles with `std`.** A `std` import can pass tests and break the real
  build, so always also run the target build.
- **Integer fixed-point only, no floats.** Canonical suffixes: `_e7` (degrees × 10^7),
  `_mms` (mm/s), `_mdeg` (millidegrees), `_m_x100` (metres × 100), `_x100` (ratio × 100),
  `_ms` (milliseconds). Name the unit in every field.
- **Never panic on untrusted input.** Malformed, truncated, overlong, and non-ASCII input
  returns errors; arithmetic on untrusted values uses `checked_*`.
- **`Option<T>` means unavailable, not zero.** Keep that distinction visible through getters.
- **Time is a parameter.** Pass `now_ms: u32` (or equivalent) instead of reading a clock, and
  compare wraparound-safe with `wrapping_sub`.
- **Parse at the boundary.** Convert bytes to typed values once, as `nmea` does, rather than
  passing raw fields around.

## Commands (from the repo root)

```sh
cargo fmt --check
cargo clippy --all-targets                  # 4 known warnings; see note below
cargo test                                  # all workspace members
cargo test -p nmea                          # just the parser
cargo build                                 # host build
cargo build -p nmea --target riscv32imac-unknown-none-elf   # proves no_std
cargo run -p nmea --example replay          # replay tests/data/sample.nmea
```

Firmware is not a workspace member and is not built by the commands above. Build it from
its own directory:

```sh
cd firmware
cargo build     # ESP32-C6, riscv32imac-unknown-none-elf
cargo run       # flash + monitor, requires espflash
```

Do not add firmware to `members`.

The pre-existing clippy warnings (three `repeat_n`, one type-complexity) are known. Don't
clean unrelated warnings in an otherwise focused change.

## Change discipline

- Keep diffs small and focused; don't reformat or refactor code you weren't asked to touch.
- Match the existing shape: one module per sentence type, private fields with read-only
  getters, in-file `#[cfg(test)] mod tests`, integration tests under `tests/`.
- Don't add dependencies casually. Any dependency must be `no_std` and ideally no-alloc.
- Update `README.md` when the public API changes, and keep its examples compiling.
- Run `cargo fmt` and `cargo test` before you call a change done; add the target build for
  any change touching a library crate.

## Testing bar

- A new sentence type or field needs unit tests in its module **and** a pipeline/end-to-end
  test that feeds raw bytes through `NmeaParser`.
- Robustness tests assert only "does not panic": every truncation of a known-good line,
  garbage/non-ASCII bytes, and overflowing numbers.
- Prefer table-driven cases with the input in the assertion message.
