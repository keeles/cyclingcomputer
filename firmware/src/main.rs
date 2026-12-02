use nmea::{NmeaParser, Sentence};
use state::GpsState;

fn main() -> ! {
    // 1. init: clocks, I2C (GPS), SPI (display), GPIO (buttons)
    todo!();

    // 2. create: Parser, GpsState, UI, display driver
    let nmea_parser = NmeaParser::new();
    let gps_state = GpsState::new();

    loop {
        let now = millis();

        // a. read whatever bytes the GPS has; feed the parser;
        //    for each sentence: state.apply(&sentence, now)
        // b. poll buttons; turn presses into events
        // c. ui.update(&state, events, now)
        // d. every ~100-1000 ms: ui.render(&mut framebuffer); display.flush()
        // e. if recording and a new fix epoch arrived: append a track point
    }
}
