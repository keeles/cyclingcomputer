#![cfg_attr(not(test), no_std)]

const STALE_AFTER_MS: u32 = 2_000;

use nmea::{
    FixType, RmcStatus,
    Sentence::{self, Gga, Gsa, Rmc, Unknown},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    lat_e7: i32,
    lon_e7: i32,
    speed_mms: Option<u32>,
    altitude_m_x100: Option<i32>,
    sats_in_use: Option<u8>,
}

impl Position {
    pub const fn lat_e7(&self) -> i32 {
        self.lat_e7
    }

    pub const fn lon_e7(&self) -> i32 {
        self.lon_e7
    }

    pub const fn speed_mms(&self) -> Option<u32> {
        self.speed_mms
    }

    pub const fn altitude_m_x100(&self) -> Option<i32> {
        self.altitude_m_x100
    }

    pub const fn sats_in_use(&self) -> Option<u8> {
        self.sats_in_use
    }
}

fn recent(last: Option<u32>, now_ms: u32) -> bool {
    matches!(last, Some(t) if now_ms.wrapping_sub(t) < STALE_AFTER_MS)
}

fn fix_rank(fix: FixType) -> u8 {
    match fix {
        FixType::None => 0,
        FixType::TwoD => 1,
        FixType::ThreeD => 2,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpsStatus {
    Lost,
    Searching,
    Fix,
}

#[derive(Debug, Clone)]
pub struct GpsState {
    lat_e7: Option<i32>,
    lon_e7: Option<i32>,
    speed_mms: Option<u32>,
    altitude_m_x100: Option<i32>,
    geoid_sep_m_x100: Option<i32>,
    sats_in_use: Option<u8>,
    fix: FixType,
    hdop_x100: Option<u32>,
    vdop_x100: Option<u32>,
    pdop_x100: Option<u32>,
    last_rmc_ms: Option<u32>, // when each piece last updated
    last_gga_ms: Option<u32>,
    last_gsa_ms: Option<u32>,
    last_any_ms: Option<u32>,
    last_fix_utc_ms: Option<u32>,
    // Last time we saw a GSA fix report at least as strong as the current fix.
    // Used to let a genuine downgrade through once stronger evidence goes stale.
    last_fix_evidence_ms: Option<u32>,
}

impl Default for GpsState {
    fn default() -> Self {
        Self::new()
    }
}

impl GpsState {
    pub const fn new() -> Self {
        Self {
            lat_e7: None,
            lon_e7: None,
            speed_mms: None,
            altitude_m_x100: None,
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
            last_fix_utc_ms: None,
            last_fix_evidence_ms: None,
        }
    }

    pub const fn lat_e7(&self) -> Option<i32> {
        self.lat_e7
    }

    pub const fn lon_e7(&self) -> Option<i32> {
        self.lon_e7
    }

    pub const fn speed_mms(&self) -> Option<u32> {
        self.speed_mms
    }

    pub const fn altitude_m_x100(&self) -> Option<i32> {
        self.altitude_m_x100
    }

    pub const fn geoid_sep_m_x100(&self) -> Option<i32> {
        self.geoid_sep_m_x100
    }

    pub const fn sats_in_use(&self) -> Option<u8> {
        self.sats_in_use
    }

    pub const fn fix(&self) -> FixType {
        self.fix
    }

    pub const fn hdop_x100(&self) -> Option<u32> {
        self.hdop_x100
    }

    pub const fn vdop_x100(&self) -> Option<u32> {
        self.vdop_x100
    }

    pub const fn pdop_x100(&self) -> Option<u32> {
        self.pdop_x100
    }

    /// Merge one parsed NMEA sentence into the state.
    ///
    /// `now_ms` is the receiver's local monotonic clock (milliseconds). It is
    /// used only for staleness; it does not need to match GPS time.
    ///
    /// Returns `Some(utc_ms)` when this sentence completes a new, recordable fix
    /// epoch (an active RMC whose UTC time differs from the previous epoch).
    /// Returns `None` for everything else. Callers that only want the latest
    /// state can ignore the return value.
    pub fn apply(&mut self, s: &Sentence, now_ms: u32) -> Option<u32> {
        self.last_any_ms = Some(now_ms);

        match s {
            Rmc(rmc) => {
                self.last_rmc_ms = Some(now_ms);
                self.lat_e7 = rmc.lat_e7();
                self.lon_e7 = rmc.lon_e7();
                self.speed_mms = rmc.sog_mms();

                match rmc.utc_ms() {
                    None => {}
                    Some(t) => {
                        if rmc.status() == Some(RmcStatus::Active)
                            && Some(t) != self.last_fix_utc_ms
                        {
                            self.last_fix_utc_ms = Some(t);
                            return Some(t);
                        }
                    }
                }
            }
            Gsa(gsa) => {
                let incoming = gsa.fix_type().unwrap_or(FixType::None);
                let current_stale = !recent(self.last_gsa_ms, now_ms);
                let evidence_stale = !recent(self.last_fix_evidence_ms, now_ms);

                // Prefer the best fix across sources (e.g. GNGSA 3D beats GPGSA
                // no-fix in the same cycle). Allow a genuine downgrade when the
                // stronger evidence has gone stale, or when the incoming report is
                // at least as strong as the current one.
                let accept_fix = current_stale
                    || fix_rank(incoming) >= fix_rank(self.fix)
                    || (fix_rank(incoming) < fix_rank(self.fix) && evidence_stale);

                if accept_fix {
                    self.fix = incoming;
                    // DOPs belong to the accepted fix report. GGA may later
                    // refresh HDOP (see GGA arm).
                    self.hdop_x100 = gsa.hdop_x100();
                    self.vdop_x100 = gsa.vdop_x100();
                    self.pdop_x100 = gsa.pdop_x100();
                }

                if fix_rank(incoming) >= fix_rank(self.fix) {
                    self.last_fix_evidence_ms = Some(now_ms);
                }
                // Refresh recency even when a weaker fix is ignored, so a recent
                // GSA source is still considered alive.
                self.last_gsa_ms = Some(now_ms);
            }
            Gga(gga) => {
                self.last_gga_ms = Some(now_ms);
                // HDOP ownership (option A): GGA is the primary HDOP source when
                // fresh. PDOP/VDOP remain owned by the accepted GSA report.
                if let Some(hdop_x100) = gga.hdop_x100() {
                    self.hdop_x100 = Some(hdop_x100);
                }
                self.sats_in_use = gga.sv_in_use();
                self.altitude_m_x100 = gga.altitude_m_x100();
                self.geoid_sep_m_x100 = gga.geoid_sep_m_x100();
            }
            Unknown => { /* silently ignore any other types of data */ }
        };

        None
    }

    pub fn is_fresh(&self, now_ms: u32) -> bool {
        recent(self.last_rmc_ms, now_ms)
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
            speed_mms: self.speed_mms,
            altitude_m_x100: if gga_ok { self.altitude_m_x100 } else { None },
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
    fn best_fix_wins_across_gsa_sources() {
        let mut state = GpsState::new();
        // GNSS reports a 3D fix, then a GPS-only no-fix arrives in the same cycle.
        const GNGSA_3D: &str = "GNGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1";
        const GPGSA_NOFIX: &str = "GPGSA,A,1,,,,,,,,,,,,,99.99,99.99,99.99";

        state.apply(&parse(RMC_VALID), 0);
        state.apply(&parse(GNGSA_3D), 0);
        assert_eq!(state.fix(), FixType::ThreeD);
        assert_eq!(state.hdop_x100(), Some(130));
        assert_eq!(state.status(0), GpsStatus::Fix);

        state.apply(&parse(GPGSA_NOFIX), 100);
        assert_eq!(
            state.fix(),
            FixType::ThreeD,
            "weaker no-fix must not downgrade a 3D fix"
        );
        assert_eq!(state.hdop_x100(), Some(130), "keep DOPs from accepted fix");
        assert_eq!(state.status(100), GpsStatus::Fix);
    }

    #[test]
    fn genuine_downgrade_after_strong_evidence_goes_stale() {
        let mut state = GpsState::new();
        const GNGSA_3D: &str = "GNGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1";
        const GPGSA_NOFIX: &str = "GPGSA,A,1,,,,,,,,,,,,,99.99,99.99,99.99";

        state.apply(&parse(RMC_VALID), 0);
        state.apply(&parse(GNGSA_3D), 0);
        assert_eq!(state.fix(), FixType::ThreeD);

        // Strong evidence ages out; a fresh no-fix is then accepted as a real downgrade.
        let later = STALE_AFTER_MS + 1;
        state.apply(&parse(RMC_VALID), later);
        state.apply(&parse(GPGSA_NOFIX), later);
        assert_eq!(state.fix(), FixType::None);
        assert_eq!(state.status(later), GpsStatus::Searching);
    }

    #[test]
    fn fresh_no_fix_does_not_override_fresh_stronger_fix() {
        let mut state = GpsState::new();
        const GNGSA_3D: &str = "GNGSA,A,3,04,05,,09,12,,,24,,,,,2.5,1.3,2.1";
        const GPGSA_NOFIX: &str = "GPGSA,A,1,,,,,,,,,,,,,99.99,99.99,99.99";

        state.apply(&parse(RMC_VALID), 0);
        state.apply(&parse(GNGSA_3D), 0);
        // Another source reports no-fix while 3D evidence is still fresh.
        state.apply(&parse(GPGSA_NOFIX), 500);
        assert_eq!(state.fix(), FixType::ThreeD);

        // But once the 3D evidence window passes without a 3D refresh, downgrade.
        let later = 500 + STALE_AFTER_MS;
        state.apply(&parse(RMC_VALID), later);
        state.apply(&parse(GPGSA_NOFIX), later);
        assert_eq!(state.fix(), FixType::None);
    }

    #[test]
    fn gga_owns_hdop_when_fresh() {
        let mut state = GpsState::new();
        // GSA reports HDOP 1.3 (x100 = 130). GGA reports HDOP 0.9 (x100 = 90).
        state.apply(&parse(GSA_3D), 0);
        assert_eq!(state.hdop_x100(), Some(130));
        assert_eq!(state.vdop_x100(), Some(210));
        assert_eq!(state.pdop_x100(), Some(250));

        state.apply(&parse(GGA_FIX), 100);
        // Option A: GGA owns HDOP when present; PDOP/VDOP remain from GSA.
        assert_eq!(state.hdop_x100(), Some(90));
        assert_eq!(state.vdop_x100(), Some(210));
        assert_eq!(state.pdop_x100(), Some(250));
    }

    #[test]
    fn gga_missing_hdop_does_not_clear_gsa_dop() {
        let mut state = GpsState::new();
        const GGA_NO_HDOP: &str = "GPGGA,123519,4807.038,N,01131.000,E,1,08,,545.4,M,46.9,M,,";

        state.apply(&parse(GSA_3D), 0);
        state.apply(&parse(GGA_NO_HDOP), 100);
        assert_eq!(
            state.hdop_x100(),
            Some(130),
            "missing GGA HDOP must not erase GSA HDOP"
        );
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

    #[test]
    fn active_rmc_triggers_epoch_once() {
        let mut state = GpsState::new();

        let first = state.apply(&parse(RMC_VALID), 0);
        let second = state.apply(&parse(RMC_VALID), 1_000);

        assert_eq!(
            first,
            Some(45_319_000),
            "first active RMC should start a new epoch"
        );
        assert_eq!(
            second, None,
            "same utc_ms should not trigger a second epoch"
        );
    }

    #[test]
    fn active_rmc_new_utc_is_new_epoch() {
        let mut state = GpsState::new();
        const RMC_VALID_NEXT_SEC: &str =
            "GPRMC,123520,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W";

        assert_eq!(state.apply(&parse(RMC_VALID), 0), Some(45_319_000));
        assert_eq!(
            state.apply(&parse(RMC_VALID_NEXT_SEC), 1_000),
            Some(45_320_000)
        );
    }

    #[test]
    fn void_rmc_does_not_trigger_epoch() {
        let mut state = GpsState::new();

        assert_eq!(state.apply(&parse(RMC_VOID), 0), None);
    }

    #[test]
    fn non_rmc_sentences_do_not_trigger_epoch() {
        let mut state = GpsState::new();

        assert_eq!(state.apply(&parse(GGA_FIX), 0), None);
        assert_eq!(state.apply(&parse(GSA_3D), 0), None);
        assert_eq!(state.apply(&Sentence::Unknown, 0), None);
    }

    #[test]
    fn active_rmc_missing_utc_does_not_trigger_epoch() {
        let mut state = GpsState::new();
        const RMC_ACTIVE_NO_TIME: &str =
            "GPRMC,,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W";

        assert_eq!(state.apply(&parse(RMC_ACTIVE_NO_TIME), 0), None);
    }

    #[test]
    fn midnight_wrap_is_new_epoch() {
        let mut state = GpsState::new();
        const RMC_BEFORE_MIDNIGHT: &str =
            "GPRMC,235959,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W";
        const RMC_AFTER_MIDNIGHT: &str =
            "GPRMC,000000,A,4807.038,N,01131.000,E,022.4,084.4,240394,003.1,W";

        assert_eq!(
            state.apply(&parse(RMC_BEFORE_MIDNIGHT), 0),
            Some(86_399_000)
        );
        assert_eq!(state.apply(&parse(RMC_AFTER_MIDNIGHT), 1_000), Some(0));
    }

    #[test]
    fn void_rmc_does_not_consume_epoch_key() {
        let mut state = GpsState::new();

        assert_eq!(state.apply(&parse(RMC_VALID), 0), Some(45_319_000));
        assert_eq!(state.apply(&parse(RMC_VOID), 500), None);
        // Same utc as the first fix: still the same epoch, so no new trigger.
        assert_eq!(state.apply(&parse(RMC_VALID), 1_000), None);
    }
}
