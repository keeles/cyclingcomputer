use gps_state::{GpsState, GpsStatus};
use nmea::{FixType, NmeaParser};

fn frame(payload: &str) -> Vec<u8> {
    let sum = payload.bytes().fold(0u8, |acc, b| acc ^ b);
    format!("${payload}*{sum:02X}\r\n").into_bytes()
}

fn feed_sentence(state: &mut GpsState, payload: &str, now_ms: u32) -> Option<u32> {
    // Parse a single framed sentence and apply it.
    let mut parser = NmeaParser::new();
    for b in frame(payload) {
        if let Some(msg) = parser.feed(b) {
            let sentence = msg.unwrap_or_else(|e| panic!("parse error for {payload}: {e:?}"));
            return state.apply(&sentence, now_ms);
        }
    }
    panic!("no sentence produced: {payload}");
}

#[test]
fn replay_log_produces_sensible_state_over_time() {
    // Synthetic 1 Hz log: GGA + GSA + RMC per epoch (RMC last, so the epoch
    // trigger happens once the full fix has been merged).
    // Times advance by 1s; now_ms is the receiver's local ms clock.
    let epochs: &[(&str, &str, &str, u32, i32, i32)] = &[
        (
            "GPGGA,120000,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,",
            "GPGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1",
            "GPRMC,120000,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W",
            0,
            48_117_3000, // 48.1173000 deg * 1e7 (see nmea coord tests)
            11_516_6667,
        ),
        (
            "GPGGA,120001,4807.100,N,01131.100,E,1,08,0.9,550.0,M,46.9,M,,",
            "GPGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1",
            "GPRMC,120001,A,4807.100,N,01131.100,E,010.0,090.0,230394,003.1,W",
            1_000,
            48_118_3333,
            11_518_3333,
        ),
        (
            "GPGGA,120002,4807.200,N,01131.200,E,1,08,0.9,560.0,M,46.9,M,,",
            "GPGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1",
            "GPRMC,120002,A,4807.200,N,01131.200,E,010.0,090.0,230394,003.1,W",
            2_000,
            48_120_0000,
            11_520_0000,
        ),
    ];

    let mut state = GpsState::new();
    assert_eq!(state.status(0), GpsStatus::Lost);

    // Pre-fix noise: a void RMC should not produce a recordable epoch.
    let triggered = feed_sentence(&mut state, "GPRMC,115959,V,,,,,,,230394,,", 0);
    assert_eq!(triggered, None);
    assert_eq!(state.status(0), GpsStatus::Searching);

    let mut recorded = 0u32;
    for (gga, gsa, rmc, now_ms, want_lat, want_lon) in epochs {
        let gga_triggered = feed_sentence(&mut state, gga, *now_ms);
        let gsa_triggered = feed_sentence(&mut state, gsa, *now_ms);
        let rmc_triggered = feed_sentence(&mut state, rmc, *now_ms);

        assert_eq!(
            gga_triggered, None,
            "GGA must not trigger an epoch at {now_ms}"
        );
        assert_eq!(
            gsa_triggered, None,
            "GSA must not trigger an epoch at {now_ms}"
        );
        let epoch_utc = rmc_triggered.expect("active RMC should trigger a new epoch");
        let expected_utc = 43_200_000 + *now_ms; // 12:00:00 UTC in ms
        assert_eq!(epoch_utc, expected_utc, "epoch utc at {now_ms}");
        recorded += 1;

        assert_eq!(state.status(*now_ms), GpsStatus::Fix);
        let pos = state
            .position(*now_ms)
            .expect("fix should yield a position");
        assert_eq!(pos.lat_e7(), *want_lat);
        assert_eq!(pos.lon_e7(), *want_lon);
        assert!(pos.speed_mms().is_some());
        assert!(pos.altitude_m_x100().is_some());
        assert_eq!(pos.sats_in_use(), Some(8));
        assert_eq!(state.fix(), FixType::ThreeD);
    }
    assert_eq!(recorded, 3, "one recorded point per fix epoch");

    // Duplicate of the last epoch (replayed sentence) must not record again.
    let dup = feed_sentence(
        &mut state,
        "GPRMC,120002,A,4807.200,N,01131.200,E,010.0,090.0,230394,003.1,W",
        2_500,
    );
    assert_eq!(dup, None);

    // After silence, the fix goes stale/lost. Last RMC was seen at now_ms=2500
    // (the duplicate), so staleness is measured from that receipt time.
    assert_eq!(state.status(4_499), GpsStatus::Fix);
    assert_eq!(state.status(4_500), GpsStatus::Lost);
    assert!(state.position(4_500).is_none());
}
