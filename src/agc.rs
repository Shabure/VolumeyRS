use crate::config::AppConfig;

#[derive(Debug, Clone, Copy)]
pub struct AgcParams {
    pub target_db: f32,
    pub max_boost_db: f32,
    pub max_cut_db: f32,
    pub gate_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub idle_hold_ms: f32,
    pub idle_return_ms: f32,
}

impl Default for AgcParams {
    fn default() -> Self {
        Self {
            target_db: -14.0,
            max_boost_db: 12.0,
            max_cut_db: 18.0,
            gate_db: -48.0,
            attack_ms: 90.0,
            release_ms: 700.0,
            idle_hold_ms: 400.0,
            idle_return_ms: 1200.0,
        }
    }
}

impl AgcParams {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            target_db: cfg.agc_target_db.clamp(-24, -6) as f32,
            max_boost_db: cfg.agc_max_boost_db.clamp(0, 18) as f32,
            max_cut_db: cfg.agc_max_cut_db.clamp(0, 24) as f32,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgcPreset {
    Soft = 0,
    Normal = 1,
    Loud = 2,
}

impl AgcPreset {
    pub fn values(self) -> (i32, u32, u32) {
        match self {
            AgcPreset::Soft => (-18, 8, 20),
            AgcPreset::Normal => (-14, 12, 18),
            AgcPreset::Loud => (-10, 16, 14),
        }
    }

    pub fn from_index(i: usize) -> Option<Self> {
        match i {
            0 => Some(AgcPreset::Soft),
            1 => Some(AgcPreset::Normal),
            2 => Some(AgcPreset::Loud),
            _ => None,
        }
    }

    pub fn detect(cfg: &AppConfig) -> Option<Self> {
        let cur = (cfg.agc_target_db, cfg.agc_max_boost_db, cfg.agc_max_cut_db);
        for p in [AgcPreset::Soft, AgcPreset::Normal, AgcPreset::Loud] {
            if p.values() == cur {
                return Some(p);
            }
        }
        None
    }

    pub fn apply_to(self, cfg: &mut AppConfig) {
        let (target, boost, cut) = self.values();
        cfg.agc_target_db = target;
        cfg.agc_max_boost_db = boost;
        cfg.agc_max_cut_db = cut;
    }
}

pub fn format_agc_status(muted: bool, peak_db: f32, gate_db: f32, gain_db: f32, is_en: bool) -> String {
    if muted {
        return if is_en { "Muted" } else { "Звук выключен" }.to_string();
    }
    if peak_db < gate_db && gain_db.abs() < 0.5 {
        return if is_en { "Waiting for audio..." } else { "Ждет звук..." }.to_string();
    }
    let g = gain_db.round() as i32;
    if gain_db <= -0.5 {
        if is_en {
            format!("Quieter ({g} dB)")
        } else {
            format!("Тише ({g} дБ)")
        }
    } else if gain_db >= 0.5 {
        if is_en {
            format!("Louder (+{g} dB)")
        } else {
            format!("Громче (+{g} дБ)")
        }
    } else if is_en {
        "Balanced (0 dB)".to_string()
    } else {
        "Ровно (0 дБ)".to_string()
    }
}

#[derive(Debug, Clone)]
pub struct AgcState {
    pub active: bool,
    pub device_id: String,
    pub base_scalar: f32,
    pub base_db: f32,
    pub last_applied_scalar: f32,
    pub env_db: f32,
    pub gain_db: f32,
    pub last_peak_db: f32,
    pub silence_ms: f32,
}

impl Default for AgcState {
    fn default() -> Self {
        Self {
            active: false,
            device_id: String::new(),
            base_scalar: 0.0,
            base_db: 0.0,
            last_applied_scalar: 0.0,
            env_db: -14.0,
            gain_db: 0.0,
            last_peak_db: -60.0,
            silence_ms: 0.0,
        }
    }
}

fn one_pole_coeff(dt_ms: f32, tau_ms: f32) -> f32 {
    if tau_ms <= 0.1 {
        return 1.0;
    }
    1.0 - (-dt_ms.max(0.0) / tau_ms).exp()
}

impl AgcState {
    pub fn start(&mut self, device_id: String, base_db: f32, base_scalar: f32, target_db: f32) {
        self.active = true;
        self.device_id = device_id;
        self.base_db = base_db;
        self.base_scalar = base_scalar.clamp(0.0, 1.0);
        self.last_applied_scalar = self.base_scalar;
        self.env_db = target_db;
        self.gain_db = 0.0;
        self.last_peak_db = -60.0;
        self.silence_ms = 0.0;
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.gain_db = 0.0;
        self.last_peak_db = -60.0;
        self.silence_ms = 0.0;
    }

    pub fn step(&mut self, peak_0_1: f32, dt_ms: f32, params: &AgcParams) -> f32 {
        let clamped_peak = peak_0_1.clamp(1e-6, 1.0);
        let peak_db = (20.0 * clamped_peak.log10()).clamp(-60.0, 0.0);
        let meter_tau = if peak_db > self.last_peak_db { 50.0 } else { 280.0 };
        let meter_k = one_pole_coeff(dt_ms, meter_tau);
        self.last_peak_db = (self.last_peak_db + (peak_db - self.last_peak_db) * meter_k).clamp(-60.0, 0.0);
        if peak_db < params.gate_db {
            self.silence_ms += dt_ms.max(0.0);
            if self.silence_ms > params.idle_hold_ms {
                let k = one_pole_coeff(dt_ms, params.idle_return_ms);
                self.gain_db += (0.0 - self.gain_db) * k;
                if self.gain_db.abs() < 0.05 {
                    self.gain_db = 0.0;
                }
            }
            return self.gain_db;
        }

        self.silence_ms = 0.0;
        let env_tau = if peak_db > self.env_db {
            params.attack_ms
        } else {
            params.release_ms
        };
        let env_k = one_pole_coeff(dt_ms, env_tau);
        self.env_db += (peak_db - self.env_db) * env_k;

        let desired_gain = (params.target_db - self.env_db)
            .clamp(-params.max_cut_db, params.max_boost_db);
        let gain_tau = if desired_gain < self.gain_db {
            params.attack_ms
        } else {
            params.release_ms
        };
        let gain_k = one_pole_coeff(dt_ms, gain_tau);
        self.gain_db += (desired_gain - self.gain_db) * gain_k;
        self.gain_db = self.gain_db.clamp(-params.max_cut_db, params.max_boost_db);
        self.gain_db
    }

    pub fn compute_target_db(base_db: f32, gain_db: f32, min_db: f32, max_db: f32) -> f32 {
        (base_db + gain_db).clamp(min_db, max_db)
    }

    pub fn detect_external_override(current_scalar: f32, last_applied_scalar: f32) -> bool {
        (current_scalar - last_applied_scalar).abs() > 0.03
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loud_spike_triggers_fast_negative_cut() {
        let params = AgcParams::default();
        let mut st = AgcState::default();
        st.start("dev".to_string(), -20.0, 0.2, params.target_db);
        for _ in 0..5 {
            st.step(0.95, 40.0, &params); // 200 ms total
        }
        assert!(st.gain_db < -8.0, "expected fast cut < -8 dB, got {}", st.gain_db);
    }

    #[test]
    fn quiet_clip_boosts_smoothly_without_overshoot() {
        let params = AgcParams::default();
        let mut st = AgcState::default();
        st.start("dev".to_string(), -20.0, 0.2, params.target_db);
        for _ in 0..100 {
            st.step(0.05, 40.0, &params); // ~ -26 dBFS
        }
        assert!(st.gain_db > 8.0 && st.gain_db <= params.max_boost_db + 0.01, "gain={}", st.gain_db);
        // Very quiet above gate still never exceeds max_boost_db
        for _ in 0..100 {
            st.step(0.01, 40.0, &params); // -40 dBFS
        }
        assert!(st.gain_db <= params.max_boost_db + 0.001);
    }

    #[test]
    fn silence_never_boosts_and_returns_to_zero() {
        let params = AgcParams::default();
        let mut st = AgcState::default();
        st.start("dev".to_string(), -20.0, 0.2, params.target_db);
        for _ in 0..40 {
            st.step(0.05, 40.0, &params);
        }
        let boosted = st.gain_db;
        assert!(boosted > 4.0);
        for _ in 0..60 {
            st.step(0.0005, 40.0, &params); // -66 dBFS silence
        }
        assert!(st.gain_db < boosted * 0.5, "expected decay toward 0, boosted={boosted} now={}", st.gain_db);
        // Starting from 0 dB in silence stays at 0 dB
        let mut st2 = AgcState::default();
        st2.start("dev".to_string(), -20.0, 0.2, params.target_db);
        for _ in 0..50 {
            st2.step(0.0, 40.0, &params);
        }
        assert_eq!(st2.gain_db, 0.0);
    }

    #[test]
    fn external_override_detection_and_db_clamp() {
        assert!(!AgcState::detect_external_override(0.20, 0.21));
        assert!(AgcState::detect_external_override(0.25, 0.20));
        assert_eq!(AgcState::compute_target_db(-20.0, -50.0, -65.0, 0.0), -65.0);
        assert_eq!(AgcState::compute_target_db(-10.0, 20.0, -65.0, 0.0), 0.0);
    }

    #[test]
    fn preset_roundtrip_and_human_status() {
        let mut cfg = AppConfig::default();
        assert_eq!(AgcPreset::detect(&cfg), Some(AgcPreset::Normal));
        AgcPreset::Soft.apply_to(&mut cfg);
        assert_eq!((cfg.agc_target_db, cfg.agc_max_boost_db, cfg.agc_max_cut_db), (-18, 8, 20));
        assert_eq!(AgcPreset::detect(&cfg), Some(AgcPreset::Soft));
        assert_eq!(AgcPreset::from_index(2), Some(AgcPreset::Loud));
        assert_eq!(AgcPreset::from_index(9), None);
        AgcPreset::Loud.apply_to(&mut cfg);
        assert_eq!(AgcPreset::detect(&cfg), Some(AgcPreset::Loud));

        assert_eq!(format_agc_status(true, -10.0, -48.0, 0.0, false), "Звук выключен");
        assert_eq!(format_agc_status(false, -55.0, -48.0, 0.0, false), "Ждет звук...");
        assert_eq!(format_agc_status(false, -8.0, -48.0, -6.2, false), "Тише (-6 дБ)");
        assert_eq!(format_agc_status(false, -25.0, -48.0, 4.7, false), "Громче (+5 дБ)");
        assert_eq!(format_agc_status(false, -14.0, -48.0, 0.1, true), "Balanced (0 dB)");
    }
}
