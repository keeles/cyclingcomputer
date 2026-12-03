#![cfg_attr(not(test), no_std)]

const STALE_AFTER_MS: u32 = 2_000;

use nmea::{
    FixType,
    Sentence::{self, Gga, Gsa, Rmc, Unknown},
};

pub struct Position {
    pub lat_e7: i32,
    pub lon_e7: i32,
    pub speed_mm_s: Option<u32>,
    pub altitude_cm: Option<i32>,
    pub sats_in_use: Option<u8>,
}

fn recent(last: Option<u32>, now_ms: u32) -> bool {
    matches!(last, Some(t) if now_ms.wrapping_sub(t) < STALE_AFTER_MS)
}

#[derive(PartialEq, Debug)]
pub enum GpsStatus {
    Lost,
    Searching,
    Fix,
}

pub struct GpsState {
    pub lat_e7: Option<i32>,
    pub lon_e7: Option<i32>,
    pub speed_mm_s: Option<u32>,
    pub altitude_cm: Option<i32>,
    pub geoid_sep_m_x100: Option<i32>,
    pub sats_in_use: Option<u8>,
    pub fix: FixType, // None / TwoD / ThreeD
    pub hdop_x100: Option<u32>,
    pub vdop_x100: Option<u32>,
    pub pdop_x100: Option<u32>,
    last_rmc_ms: Option<u32>, // when each piece last updated
    last_gga_ms: Option<u32>,
    last_gsa_ms: Option<u32>,
    last_any_ms: Option<u32>,
}

impl GpsState {
    pub const fn new() -> Self {
        Self {
            lat_e7: None,
            lon_e7: None,
            speed_mm_s: None,
            altitude_cm: None,
            geoid_sep_m_x100: None,
            sats_in_use: None,
            fix: FixType::None,
            hdop_x100: None,
            vdop_x100: None,
            pdop_x100: None,
            last_rmc_ms: None,
            last_gga_ms: None,
            last_gsa_ms: None,
            last_any_ms: None,
        }
    }

    pub fn apply(&mut self, s: &Sentence, now_ms: u32) {
        self.last_any_ms = Some(now_ms);

        match s {
            Rmc(rmc) => {
                self.last_rmc_ms = Some(now_ms);
                self.lat_e7 = rmc.lat_e7();
                self.lon_e7 = rmc.lon_e7();
                self.speed_mm_s = rmc.sog_mms();
            }
            Gsa(gsa) => {
                self.last_gsa_ms = Some(now_ms);
                self.fix = gsa.fix_type().unwrap_or(FixType::None);
                self.hdop_x100 = gsa.hdop_x100();
                self.vdop_x100 = gsa.vdop_x100();
                self.pdop_x100 = gsa.pdop_x100();
            }
            Gga(gga) => {
                self.last_gga_ms = Some(now_ms);
                self.hdop_x100 = gga.hdop_x100();
                self.sats_in_use = gga.sv_in_use();
                self.altitude_cm = gga.altitude_m_x100();
                self.geoid_sep_m_x100 = gga.geoid_sep_m_x100();
            }
            Unknown => { /* silently ignore any other types of data */ }
        };
    }

    pub fn is_fresh(&self, now_ms: u32) -> bool {
        match self.last_rmc_ms {
            None => false,
            Some(last_updated) => now_ms.wrapping_sub(last_updated) < STALE_AFTER_MS,
        }
    }

    pub fn position(&self, now_ms: u32) -> Option<Position> {
        if !recent(self.last_rmc_ms, now_ms) {
            return None;
        }
        if recent(self.last_gsa_ms, now_ms) && self.fix == FixType::None {
            return None; // a recent "no fix" overrides
        }
        let (lat_e7, lon_e7) = (self.lat_e7?, self.lon_e7?);
        let gga_ok = recent(self.last_gga_ms, now_ms);
        Some(Position {
            lat_e7,
            lon_e7,
            speed_mm_s: self.speed_mm_s,
            altitude_cm: if gga_ok { self.altitude_cm } else { None },
            sats_in_use: if gga_ok { self.sats_in_use } else { None },
        })
    }

    pub fn status(&self, now_ms: u32) -> GpsStatus {
        if !recent(self.last_any_ms, now_ms) {
            GpsStatus::Lost
        } else if self.position(now_ms).is_some() {
            GpsStatus::Fix
        } else {
            GpsStatus::Searching
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nmea::NmeaParser;

    fn gsa_nofix() -> String {
        // mode, fix type 1, 12 empty satellite slots, then three 99.99 DOPs
        format!("GPGSA,A,1{}99.99,99.99,99.99", ",".repeat(13))
    }

    /// "GPRMC,..." -> b"$GPRMC,...*6A\r\n", checksum computed for you.
    fn frame(payload: &str) -> Vec<u8> {
        let sum = payload.bytes().fold(0u8, |acc, b| acc ^ b);
        format!("${payload}*{sum:02X}\r\n").into_bytes()
    }

    /// Run one payload through the real parser and return the Sentence.
    fn parse(payload: &str) -> Sentence {
        let mut parser = NmeaParser::new();
        for b in frame(payload) {
            if let Some(sentence) = parser.feed(b) {
                return sentence.unwrap_or_else(|e| panic!("could not parse {payload}: {e:?}"));
            }
        }
        panic!("payload produced no sentence: {payload}");
    }

    // ---------- sample payloads (no '$', no checksum) ----------

    const RMC_VALID: &str = "GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W";
    const RMC_VOID: &str = "GPRMC,123519,V,,,,,,,230394,,";
    const GGA_FIX: &str = "GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,";
    const GSA_3D: &str = "GPGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1";

    #[test]
    fn new_state_is_lost() {
        let state = GpsState::new();
        assert_eq!(state.status(0), GpsStatus::Lost);
    }

    #[test]
    fn fix_goes_lost_after_silence() {
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), 0);

        assert_eq!(state.status(0), GpsStatus::Fix);
        assert_eq!(state.status(STALE_AFTER_MS - 1), GpsStatus::Fix);
        assert_eq!(state.status(STALE_AFTER_MS), GpsStatus::Lost); // boundary: '<' means equal is stale
    }

    #[test]
    fn status_over_time_table() {
        const T0: u32 = 1_000;
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), T0);

        // (now_ms, expected status): one scenario, many "params"
        let cases = [
            (T0, GpsStatus::Fix),
            (T0 + STALE_AFTER_MS - 1, GpsStatus::Fix),
            (T0 + STALE_AFTER_MS, GpsStatus::Lost),
            (T0 + 10_000, GpsStatus::Lost),
        ];
        for (now_ms, expected) in cases {
            assert_eq!(state.status(now_ms), expected, "at now_ms = {now_ms}");
        }
    }

    #[test]
    fn void_rmc_means_searching() {
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VOID), 0);

        assert_eq!(state.status(0), GpsStatus::Searching);
    }

    #[test]
    fn unknown_sentence_keeps_link_alive() {
        const T0: u32 = 0;
        const T1: u32 = 1_500;
        const T2: u32 = 3_000;
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), T0);
        state.apply(&Sentence::Unknown, T1);

        assert_eq!(state.status(T2), GpsStatus::Searching);
    }

    #[test]
    fn gga_alone_never_gives_a_fix() {
        // apply parse(GGA_FIX) only; status should not be Fix
        let mut state = GpsState::new();
        state.apply(&parse(GGA_FIX), 0);

        assert_eq!(state.status(0), GpsStatus::Searching);
    }

    #[test]
    fn timestamps_survive_u32_wraparound() {
        // apply RMC at u32::MAX - 500; status(500) is 1001 ms later: still Fix
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), u32::MAX - 500);
        assert_eq!(state.status(500), GpsStatus::Fix);
    }

    #[test]
    fn valid_then_void_rmc_drops_to_searching() {
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), 0);
        state.apply(&parse(RMC_VOID), 1_000);

        assert_eq!(state.status(1_000), GpsStatus::Searching);
    }

    #[test]
    fn recent_gsa_no_fix_vetoes_position() {
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), 0);
        state.apply(&parse(&gsa_nofix()), 0);

        assert_eq!(state.status(0), GpsStatus::Searching);
    }

    #[test]
    fn gsa_alone_is_searching() {
        let mut state = GpsState::new();
        state.apply(&parse(GSA_3D), 0);

        assert_eq!(state.status(0), GpsStatus::Searching);
    }

    #[test]
    fn recovers_after_silence() {
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), 0);
        assert_eq!(state.status(5_000), GpsStatus::Lost);

        state.apply(&parse(RMC_VALID), 5_000);
        assert_eq!(state.status(5_000), GpsStatus::Fix);
    }

    // Only once position() exists:
    #[test]
    fn status_and_position_never_disagree() {
        let mut state = GpsState::new();
        state.apply(&parse(RMC_VALID), 1_000);
        state.apply(&parse(GGA_FIX), 1_000);
        state.apply(&parse(GSA_3D), 1_000);

        // sweep from the update time onward (earlier times would look like wraparound)
        for now_ms in (1_000..11_000).step_by(100) {
            let has_fix = state.status(now_ms) == GpsStatus::Fix;
            assert_eq!(
                has_fix,
                state.position(now_ms).is_some(),
                "at now_ms = {now_ms}"
            );
        }
    }
}
