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

    #[test]
    fn new_state_not_fresh() {}
}
