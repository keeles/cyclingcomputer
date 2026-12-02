use nmea::{
    FixType,
    Sentence::{self, Gga, Gsa, Rmc, Unknown},
};

pub struct GpsState {
    pub lat_e7: Option<i32>,
    pub lon_e7: Option<i32>,
    pub speed_mm_s: Option<u32>,
    pub altitude_cm: Option<i32>,
    pub sats_in_use: Option<u8>,
    pub fix: FixType, // None / TwoD / ThreeD
    pub hdop_x100: Option<u32>,
    last_rmc_ms: Option<u32>, // when each piece last updated
    last_gga_ms: Option<u32>,
}

impl GpsState {
    pub fn apply(&mut self, s: &Sentence, now_ms: u32) {
        /* match, merge, stamp */
        match s {
            Rmc(rmc) => {
                if self.is_fresh(now_ms) {
                    return;
                }

                self.last_rmc_ms = Some(now_ms);
                self.lat_e7 = rmc.lat_e7();
                self.lon_e7 = rmc.lon_e7();
                self.speed_mm_s = rmc.sog_mms();
            }
            Gsa(gsa) => {
                self.fix = gsa.fix_type().unwrap_or(self.fix);
                self.hdop_x100 = gsa.hdop_x100();
            }
            Gga(gga) => {
                self.last_gga_ms = Some(now_ms);
                self.sats_in_use = gga.sv_in_use();
                self.altitude_cm = gga.altitude_m_x100();
            }
            Unknown => {}
        };
    }
    pub fn is_fresh(&self, now_ms: u32) -> bool {
        match self.last_rmc_ms {
            None => false,
            Some(last_updated) => now_ms.wrapping_sub(last_updated) < 2,
        }
    }
}
