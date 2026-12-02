#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::{
    clock::CpuClock,
    main,
    time::{Duration, Instant},
};
use esp_println::println;
use gps_state::GpsState;
use nmea::NmeaParser;

// Required by the ESP-IDF bootloader; must exist exactly once per binary.
esp_bootloader_esp_idf::esp_app_desc!();

#[main]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let _peripherals = esp_hal::init(config);

    let mut _nmea_parser = NmeaParser::new();
    let mut _gps_state = GpsState::new();

    // TODO: initialise I2C (PA1010D GPS), SPI (Sharp memory display) and buttons.
    // TODO: read GPS bytes, feed `_nmea_parser`, then call
    //       `_gps_state.apply(&sentence, now_ms)` for each parsed sentence.

    loop {
        println!("firmware up");
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(1000) {}
    }
}
