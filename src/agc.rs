use crate::config::{
    AppConfig, MAX_AGC_DB, MAX_AGC_GAIN_DB, MAX_AGC_HOLD_MS, MAX_AGC_TIME_MS, MIN_AGC_DB,
    MIN_AGC_GAIN_DB, MIN_AGC_HOLD_MS, MIN_AGC_TIME_MS,
};
use std::collections::VecDeque;

const MAX_KW_CHANNELS: usize = 32;
pub const MIN_ATTEN_FACTOR: f32 = 0.01;
/// Physical attenuation ceiling matching `-20 * log10(MIN_ATTEN_FACTOR) = 40.0 dB`.
pub const MAX_PHYSICAL_CUT_DB: f32 = 40.0;

/// Second-order biquad section in transposed direct form II.
#[derive(Debug, Clone, Copy)]
pub struct KWeightBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl KWeightBiquad {
    #[inline]
    pub fn process(&self, x: f64, s1: &mut f64, s2: &mut f64) -> f64 {
        let y = self.b0 * x + *s1;
        *s1 = self.b1 * x - self.a1 * y + *s2;
        *s2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// ITU-R BS.1770-4 K-weighting two-stage filter supporting up to 32 interleaved channels.
#[derive(Debug, Clone)]
pub struct KWeightFilter {
    stage1: KWeightBiquad,
    stage2: KWeightBiquad,
    s1: [[f64; 2]; MAX_KW_CHANNELS],
    s2: [[f64; 2]; MAX_KW_CHANNELS],
}

impl KWeightFilter {
    /// Builds exact ITU-R BS.1770-4 coefficients at 48 kHz and bilinear-mapped equivalents elsewhere.
    pub fn new(sample_rate: u32) -> Self {
        let fs = (sample_rate.max(8000)) as f64;
        let (stage1, stage2) = if (fs - 48_000.0).abs() < 1.0 {
            (
                KWeightBiquad {
                    b0: 1.535_124_859_586_97,
                    b1: -2.691_696_189_406_38,
                    b2: 1.198_392_810_852_85,
                    a1: -1.690_659_293_182_41,
                    a2: 0.732_480_774_215_85,
                },
                KWeightBiquad {
                    b0: 1.0,
                    b1: -2.0,
                    b2: 1.0,
                    a1: -1.990_047_454_833_98,
                    a2: 0.990_072_250_366_21,
                },
            )
        } else {
            // Stage 1: +4 dB high-shelf pre-filter (~1681.97 Hz, Q ~ 0.7071752369554196).
            let db_gain = 3.999_843_853_973_347f64;
            let f0_1 = 1681.974_450_955_533f64;
            let q1 = 0.707_175_236_955_419_6f64;
            let k1 = (std::f64::consts::PI * f0_1 / fs).tan();
            let vh = 10.0f64.powf(db_gain / 20.0);
            let vb = vh.powf(0.499_666_774_154_541_6);
            let a0_1 = 1.0 + k1 / q1 + k1 * k1;
            let stage1 = KWeightBiquad {
                b0: (vh + vb * k1 / q1 + k1 * k1) / a0_1,
                b1: 2.0 * (k1 * k1 - vh) / a0_1,
                b2: (vh - vb * k1 / q1 + k1 * k1) / a0_1,
                a1: 2.0 * (k1 * k1 - 1.0) / a0_1,
                a2: (1.0 - k1 / q1 + k1 * k1) / a0_1,
            };

            // Stage 2: RLB 2nd-order Butterworth high-pass (~38.135 Hz, Q ~ 0.5003270373238773).
            let f0_2 = 38.135_470_876_024_44f64;
            let q2 = 0.500_327_037_323_877_3f64;
            let k2 = (std::f64::consts::PI * f0_2 / fs).tan();
            let a0_2 = 1.0 + k2 / q2 + k2 * k2;
            let stage2 = KWeightBiquad {
                b0: 1.0 / a0_2,
                b1: -2.0 / a0_2,
                b2: 1.0 / a0_2,
                a1: 2.0 * (k2 * k2 - 1.0) / a0_2,
                a2: (1.0 - k2 / q2 + k2 * k2) / a0_2,
            };
            (stage1, stage2)
        };
        Self {
            stage1,
            stage2,
            s1: [[0.0; 2]; MAX_KW_CHANNELS],
            s2: [[0.0; 2]; MAX_KW_CHANNELS],
        }
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.s1 = [[0.0; 2]; MAX_KW_CHANNELS];
        self.s2 = [[0.0; 2]; MAX_KW_CHANNELS];
    }

    #[inline]
    pub fn process_sample(&mut self, ch: usize, sample: f32) -> f64 {
        let c = ch.min(MAX_KW_CHANNELS - 1);
        let x = if sample.is_finite() { sample as f64 } else { 0.0 };
        let [a1, b1] = &mut self.s1[c];
        let mid = self.stage1.process(x, a1, b1);
        let [a2, b2] = &mut self.s2[c];
        let y = self.stage2.process(mid, a2, b2);
        if y.is_finite() { y } else { 0.0 }
    }
}

/// Rolling short-term energy window (default 300 ms) computing K-weighted RMS amplitude without float drift.
#[derive(Debug, Clone)]
pub struct LufsWindow {
    ring: VecDeque<(f64, u32)>,
    total_frames: u64,
    max_frames: u64,
}

impl LufsWindow {
    pub fn new(sample_rate: u32, window_ms: u32) -> Self {
        let sr = sample_rate.max(8000) as u64;
        let max_frames = (sr * (window_ms.max(20) as u64) / 1000).max(160);
        Self {
            ring: VecDeque::with_capacity(64),
            total_frames: 0,
            max_frames,
        }
    }

    pub fn push_block(&mut self, block_sum_sq: f64, frames: u32) {
        if frames == 0 {
            return;
        }
        let (energy, eff_frames) = if block_sum_sq.is_finite() && block_sum_sq > 0.0 {
            if (frames as u64) > self.max_frames {
                let eff = self.max_frames.min(u32::MAX as u64) as u32;
                let scale = (eff as f64) / (frames as f64);
                (block_sum_sq * scale, eff)
            } else {
                (block_sum_sq, frames)
            }
        } else {
            (0.0, frames.min(self.max_frames.min(u32::MAX as u64).max(1) as u32))
        };
        self.ring.push_back((energy, eff_frames));
        self.total_frames = self.total_frames.saturating_add(eff_frames as u64);
        while self.total_frames > self.max_frames && self.ring.len() > 1 {
            if let Some((_, old_f)) = self.ring.front().copied() {
                if self.total_frames - (old_f as u64) < self.max_frames / 2 {
                    break;
                }
                self.ring.pop_front();
                self.total_frames = self.total_frames.saturating_sub(old_f as u64);
            } else {
                break;
            }
        }
    }

    pub fn rms_linear(&self) -> f32 {
        if self.total_frames == 0 || self.ring.is_empty() {
            return 0.0;
        }
        let sum_sq: f64 = self.ring.iter().map(|(e, _)| *e).sum();
        if sum_sq <= 0.0 || !sum_sq.is_finite() {
            return 0.0;
        }
        (sum_sq / (self.total_frames as f64)).sqrt().clamp(0.0, 1.0) as f32
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.ring.clear();
        self.total_frames = 0;
    }
}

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
            target_db: -16.0,
            max_boost_db: 0.0,
            max_cut_db: 24.0,
            gate_db: -50.0,
            attack_ms: 40.0,
            release_ms: 600.0,
            idle_hold_ms: 350.0,
            idle_return_ms: 1000.0,
        }
    }
}

impl AgcParams {
    pub fn from_config(cfg: &AppConfig) -> Self {
        let target_db = cfg.agc_target_db.clamp(MIN_AGC_DB, MAX_AGC_DB) as f32;
        let raw_gate = cfg.agc_gate_db.clamp(MIN_AGC_DB, MAX_AGC_DB) as f32;
        // Keep gate strictly below target so Leveler never deadlocks on loud passages.
        let gate_db = raw_gate.min(target_db - 2.0).max(MIN_AGC_DB as f32);
        Self {
            target_db,
            max_boost_db: cfg.agc_max_boost_db.clamp(MIN_AGC_GAIN_DB, MAX_AGC_GAIN_DB) as f32,
            max_cut_db: cfg.agc_max_cut_db.clamp(MIN_AGC_GAIN_DB, MAX_AGC_GAIN_DB) as f32,
            gate_db,
            attack_ms: cfg.agc_attack_ms.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS) as f32,
            release_ms: cfg.agc_release_ms.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS) as f32,
            idle_hold_ms: cfg.agc_hold_ms.clamp(MIN_AGC_HOLD_MS, MAX_AGC_HOLD_MS) as f32,
            idle_return_ms: cfg.agc_return_ms.clamp(MIN_AGC_TIME_MS, MAX_AGC_TIME_MS) as f32,
        }
    }
}

/// Dynamics speed presets (adjust ONLY attack/release/hold/return, never target or boost).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgcPreset {
    Fast = 0,
    Medium = 1,
    Smooth = 2,
}

impl AgcPreset {
    /// Returns `(attack_ms, release_ms, hold_ms, return_ms)`.
    pub fn dynamics(self) -> (u32, u32, u32, u32) {
        match self {
            AgcPreset::Fast => (20, 350, 250, 700),
            AgcPreset::Medium => (40, 600, 350, 1000),
            AgcPreset::Smooth => (120, 1400, 600, 1800),
        }
    }

    pub fn from_index(i: usize) -> Option<Self> {
        match i {
            0 => Some(AgcPreset::Fast),
            1 => Some(AgcPreset::Medium),
            2 => Some(AgcPreset::Smooth),
            _ => None,
        }
    }

    pub fn detect(cfg: &AppConfig) -> Option<Self> {
        let cur = (
            cfg.agc_attack_ms,
            cfg.agc_release_ms,
            cfg.agc_hold_ms,
            cfg.agc_return_ms,
        );
        for p in [AgcPreset::Fast, AgcPreset::Medium, AgcPreset::Smooth] {
            if p.dynamics() == cur {
                return Some(p);
            }
        }
        None
    }

    pub fn apply_to(self, cfg: &mut AppConfig) {
        let (atk, rel, hold, ret) = self.dynamics();
        cfg.agc_attack_ms = atk;
        cfg.agc_release_ms = rel;
        cfg.agc_hold_ms = hold;
        cfg.agc_return_ms = ret;
    }
}

pub fn format_agc_status(muted: bool, level_db: f32, gate_db: f32, gain_db: f32, is_en: bool) -> String {
    if muted {
        return if is_en { "Muted" } else { "Звук выключен" }.to_string();
    }
    if level_db < gate_db && gain_db.abs() < 0.5 {
        return if is_en { "Waiting for audio..." } else { "Ждет звук..." }.to_string();
    }
    let g = gain_db.round() as i32;
    if gain_db <= -0.5 {
        if is_en {
            format!("Ducked ({g} dB)")
        } else {
            format!("Прижато ({g} дБ)")
        }
    } else if gain_db >= 0.5 {
        if is_en {
            format!("Boosted (+{g} dB)")
        } else {
            format!("Усилено (+{g} дБ)")
        }
    } else if is_en {
        "In range (0 dB)".to_string()
    } else {
        "В норме (0 дБ)".to_string()
    }
}

#[derive(Debug, Clone)]
pub struct AgcState {
    pub active: bool,
    pub device_id: String,
    pub base_scalar: f32,
    pub base_db: f32,
    pub last_applied_scalar: f32,
    pub applied_atten_factor: f32,
    pub boost_applied: bool,
    pub using_loopback: bool,
    pub win_loudness_eq_active: bool,
    pub env_db: f32,
    pub gain_db: f32,
    pub last_peak_db: f32,
    pub silence_ms: f32,
    pub last_applied_boost_db: f32,
    pub ceiling_db_learned: Option<(u32, f32)>,
}

impl Default for AgcState {
    fn default() -> Self {
        Self {
            active: false,
            device_id: String::new(),
            base_scalar: 0.0,
            base_db: 0.0,
            last_applied_scalar: 0.0,
            applied_atten_factor: 1.0,
            boost_applied: false,
            using_loopback: false,
            win_loudness_eq_active: false,
            env_db: -16.0,
            gain_db: 0.0,
            last_peak_db: -96.0,
            silence_ms: 0.0,
            last_applied_boost_db: 0.0,
            ceiling_db_learned: None,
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
        self.applied_atten_factor = 1.0;
        self.boost_applied = false;
        self.env_db = target_db;
        self.gain_db = 0.0;
        self.last_peak_db = -96.0;
        self.silence_ms = 0.0;
        self.last_applied_boost_db = 0.0;
        self.ceiling_db_learned = None;
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.applied_atten_factor = 1.0;
        self.boost_applied = false;
        self.using_loopback = false;
        self.win_loudness_eq_active = false;
        self.gain_db = 0.0;
        self.last_peak_db = -96.0;
        self.silence_ms = 0.0;
        self.last_applied_boost_db = 0.0;
        self.ceiling_db_learned = None;
    }

    /// Reconstructs pre-session-attenuation `(lufs_db, peak_db)` while preserving true silence.
    pub fn reconstruct_raw_db(measured_rms: f32, measured_peak: f32, applied_atten_factor: f32) -> (f32, f32) {
        if !measured_rms.is_finite()
            || !measured_peak.is_finite()
            || (measured_rms < 1e-6 && measured_peak < 1e-6)
        {
            return (-120.0, -120.0);
        }
        let inv = 1.0 / applied_atten_factor.clamp(MIN_ATTEN_FACTOR, 1.0);
        let raw_rms = (measured_rms.max(0.0) * inv).min(1.0);
        let raw_peak = (measured_peak.max(0.0) * inv).min(1.0);
        (
            20.0 * raw_rms.max(1e-6).log10(),
            20.0 * raw_peak.max(1e-6).log10(),
        )
    }

    /// Converts negative attenuation gain in dB to a session scalar multiplier in `[MIN_ATTEN_FACTOR..=1.0]`.
    pub fn gain_db_to_atten_factor(gain_db: f32) -> f32 {
        if !gain_db.is_finite() || gain_db >= 0.0 {
            1.0
        } else {
            10f32.powf(gain_db / 20.0).clamp(MIN_ATTEN_FACTOR, 1.0)
        }
    }

    /// Dual-detector (LUFS RMS + fast peak safety) gain computer with physical actuator anti-windup.
    pub fn step_lufs_bounded(
        &mut self,
        raw_lufs_db: f32,
        raw_peak_db: f32,
        dt_ms: f32,
        params: &AgcParams,
        max_reachable_boost_db: f32,
        max_reachable_cut_db: f32,
    ) -> f32 {
        let eff_cut = params
            .max_cut_db
            .min(MAX_PHYSICAL_CUT_DB)
            .min(max_reachable_cut_db.max(0.0));
        let eff_boost = params.max_boost_db.min(max_reachable_boost_db.max(0.0));
        self.gain_db = self.gain_db.clamp(-eff_cut, eff_boost);

        let display_db = raw_lufs_db.max(raw_peak_db - 6.0).clamp(-96.0, 0.0);
        let meter_tau = if display_db > self.last_peak_db { 50.0 } else { 260.0 };
        let meter_k = one_pole_coeff(dt_ms, meter_tau);
        self.last_peak_db = (self.last_peak_db + (display_db - self.last_peak_db) * meter_k).clamp(-96.0, 0.0);

        if raw_lufs_db < params.gate_db && raw_peak_db < params.gate_db + 6.0 {
            self.silence_ms += dt_ms.max(0.0);
            if self.silence_ms > params.idle_hold_ms {
                let k = one_pole_coeff(dt_ms, params.idle_return_ms);
                self.gain_db += (0.0 - self.gain_db) * k;
                if self.gain_db.abs() < 0.05 {
                    self.gain_db = 0.0;
                }
                // Decay stale envelope toward target_db so quiet speech after a loud spike is never ducked.
                self.env_db += (params.target_db - self.env_db) * k;
            }
            return self.gain_db;
        }

        self.silence_ms = 0.0;
        let detect_db = if raw_peak_db > params.target_db + 3.0 {
            raw_lufs_db.max(raw_peak_db - 3.0)
        } else {
            raw_lufs_db
        };
        let env_tau = if detect_db > self.env_db {
            params.attack_ms
        } else {
            params.release_ms
        };
        let env_k = one_pole_coeff(dt_ms, env_tau);
        self.env_db += (detect_db - self.env_db) * env_k;

        let desired_gain = (params.target_db - self.env_db).clamp(-eff_cut, eff_boost);
        let gain_tau = if desired_gain < self.gain_db {
            params.attack_ms
        } else {
            params.release_ms
        };
        let gain_k = one_pole_coeff(dt_ms, gain_tau);
        self.gain_db += (desired_gain - self.gain_db) * gain_k;
        self.gain_db = self.gain_db.clamp(-eff_cut, eff_boost);
        self.gain_db
    }

    /// Convenience wrapper using configured `max_boost_db` as reachable boost ceiling.
    #[cfg(test)]
    pub fn step_lufs(&mut self, raw_lufs_db: f32, raw_peak_db: f32, dt_ms: f32, params: &AgcParams) -> f32 {
        self.step_lufs_bounded(
            raw_lufs_db,
            raw_peak_db,
            dt_ms,
            params,
            params.max_boost_db,
            MAX_PHYSICAL_CUT_DB,
        )
    }

    pub fn compute_target_db(base_db: f32, gain_db: f32, min_db: f32, max_db: f32) -> f32 {
        (base_db + gain_db).clamp(min_db, max_db)
    }

    /// Estimates the endpoint dB corresponding to `ceiling_scalar` from its real `(base_scalar, base_db, max_db)` taper.
    pub fn estimate_ceiling_db(base_db: f32, base_scalar: f32, max_db: f32, ceiling_scalar: f32) -> f32 {
        let ceil = ceiling_scalar.clamp(0.0, 1.0);
        let base_sc = base_scalar.clamp(0.0, 1.0);
        if ceil >= 0.999 {
            return max_db;
        }
        if ceil <= base_sc + 0.001 || base_sc <= 0.001 {
            return base_db.min(max_db);
        }
        let denom = base_sc.log10(); // negative
        let slope = if denom.abs() > 1e-4 {
            ((base_db - max_db) / denom).clamp(20.0, 60.0)
        } else {
            34.0
        };
        (max_db + slope * ceil.log10()).clamp(base_db.min(max_db), max_db)
    }

    /// Computes capped Master scalar for opt-in boost so hardware volume NEVER exceeds ceiling.
    #[cfg(test)]
    pub fn boost_scalar_capped(base_scalar: f32, boost_db: f32, ceiling: f32) -> f32 {
        let cap = ceiling.clamp(0.0, 1.0);
        let raw = (base_scalar.clamp(0.0, 1.0) * 10f32.powf(boost_db.max(0.0) / 34.0)).clamp(0.0, 1.0);
        raw.min(cap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure_tone_rms_db(sample_rate: u32, freq_hz: f64) -> f64 {
        let mut kw = KWeightFilter::new(sample_rate);
        let total = sample_rate as usize;
        let settle = total / 2;
        let mut sum_sq = 0.0f64;
        let mut count = 0usize;
        for n in 0..total {
            let x = (2.0 * std::f64::consts::PI * freq_hz * (n as f64) / (sample_rate as f64)).sin() as f32;
            let y = kw.process_sample(0, x);
            if n >= settle {
                sum_sq += y * y;
                count += 1;
            }
        }
        let rms = (sum_sq / (count.max(1) as f64)).sqrt();
        20.0 * rms.max(1e-9).log10()
    }

    #[test]
    fn k_weight_filter_attenuates_sub_bass_and_boosts_presence() {
        for sr in [48_000u32, 44_100u32] {
            let db_20 = measure_tone_rms_db(sr, 20.0);
            let db_1k = measure_tone_rms_db(sr, 1000.0);
            let db_4k = measure_tone_rms_db(sr, 4000.0);
            assert!(
                db_20 < db_1k - 8.0 && db_1k < db_4k,
                "sr={sr}: expected 20Hz ({db_20:.2}) << 1kHz ({db_1k:.2}) < 4kHz ({db_4k:.2})"
            );
        }
    }

    #[test]
    fn lufs_window_tracks_energy_and_decays_with_silence() {
        let mut win = LufsWindow::new(48_000, 300);
        for _ in 0..30 {
            win.push_block(480.0 * 0.25, 480); // 10 ms at RMS = 0.5
        }
        assert!((win.rms_linear() - 0.5).abs() < 0.02, "rms={}", win.rms_linear());
        for _ in 0..60 {
            win.push_block(0.0, 480);
        }
        assert!(win.rms_linear() < 0.01, "expected decay to silence, got {}", win.rms_linear());
    }

    #[test]
    fn reconstruct_raw_db_is_exact_and_preserves_silence() {
        let (s_rms, s_pk) = AgcState::reconstruct_raw_db(0.0, 0.0, 0.06);
        assert_eq!((s_rms, s_pk), (-120.0, -120.0));
        let (nan_rms, nan_pk) = AgcState::reconstruct_raw_db(f32::NAN, 0.5, 0.5);
        assert_eq!((nan_rms, nan_pk), (-120.0, -120.0));

        let atten = AgcState::gain_db_to_atten_factor(-18.0);
        let raw_lin = 10f32.powf(-6.0 / 20.0);
        let (rec_rms, rec_pk) = AgcState::reconstruct_raw_db(raw_lin * atten, raw_lin * atten, atten);
        assert!((rec_rms - (-6.0)).abs() < 0.05, "rec_rms={rec_rms}");
        assert!((rec_pk - (-6.0)).abs() < 0.05, "rec_pk={rec_pk}");
    }

    #[test]
    fn default_limiter_never_boosts_quiet_audio() {
        let params = AgcParams::default();
        assert_eq!(params.max_boost_db, 0.0);
        let mut st = AgcState::default();
        st.start("dev".to_string(), -16.0, 0.35, params.target_db);
        for _ in 0..120 {
            st.step_lufs(-30.0, -26.0, 25.0, &params);
        }
        assert_eq!(st.gain_db, 0.0, "default limiter must NEVER boost quiet audio");
    }

    #[test]
    fn loud_spike_ducks_fast_with_attack_and_recovers_with_release() {
        let mut fast_cfg = AppConfig::default();
        AgcPreset::Fast.apply_to(&mut fast_cfg);
        let fast_p = AgcParams::from_config(&fast_cfg);

        let mut smooth_cfg = AppConfig::default();
        AgcPreset::Smooth.apply_to(&mut smooth_cfg);
        let smooth_p = AgcParams::from_config(&smooth_cfg);

        let mut st_fast = AgcState::default();
        let mut st_smooth = AgcState::default();
        st_fast.start("dev".to_string(), -16.0, 0.35, fast_p.target_db);
        st_smooth.start("dev".to_string(), -16.0, 0.35, smooth_p.target_db);
        for _ in 0..4 {
            st_fast.step_lufs(-4.0, -1.0, 25.0, &fast_p);
            st_smooth.step_lufs(-4.0, -1.0, 25.0, &smooth_p);
        }
        assert!(
            st_fast.gain_db < st_smooth.gain_db - 2.0,
            "fast={} should duck more than smooth={} in 100 ms",
            st_fast.gain_db,
            st_smooth.gain_db
        );
        assert!(st_fast.gain_db < -6.0, "fast={}", st_fast.gain_db);
    }

    #[test]
    fn opt_in_boost_works_and_silence_returns_to_zero() {
        let params = AgcParams {
            target_db: -14.0,
            max_boost_db: 12.0,
            max_cut_db: 24.0,
            gate_db: -50.0,
            attack_ms: 40.0,
            release_ms: 400.0,
            idle_hold_ms: 200.0,
            idle_return_ms: 500.0,
        };
        let mut st = AgcState::default();
        st.start("dev".to_string(), -20.0, 0.25, params.target_db);
        for _ in 0..100 {
            st.step_lufs(-26.0, -22.0, 25.0, &params);
        }
        assert!(st.gain_db > 6.0 && st.gain_db <= 12.01, "gain={}", st.gain_db);
        for _ in 0..120 {
            st.step_lufs(-120.0, -120.0, 25.0, &params);
        }
        assert!(st.gain_db.abs() < 0.2, "expected decay to 0 in silence, got {}", st.gain_db);
    }

    #[test]
    fn speed_presets_preserve_target_and_boost_and_human_status() {
        let mut cfg = AppConfig::default();
        cfg.agc_target_db = -22;
        cfg.agc_max_boost_db = 6;
        assert_eq!(AgcPreset::detect(&cfg), Some(AgcPreset::Medium));
        AgcPreset::Fast.apply_to(&mut cfg);
        assert_eq!(cfg.agc_target_db, -22);
        assert_eq!(cfg.agc_max_boost_db, 6);
        assert_eq!(AgcPreset::detect(&cfg), Some(AgcPreset::Fast));
        assert_eq!(AgcPreset::from_index(2), Some(AgcPreset::Smooth));
        assert_eq!(AgcPreset::from_index(9), None);
        AgcPreset::Smooth.apply_to(&mut cfg);
        assert_eq!(AgcPreset::detect(&cfg), Some(AgcPreset::Smooth));
        cfg.agc_hold_ms = 999;
        assert_eq!(AgcPreset::detect(&cfg), None);

        let mut gate_cfg = AppConfig::default();
        gate_cfg.agc_target_db = -30;
        gate_cfg.agc_gate_db = -10;
        let gp = AgcParams::from_config(&gate_cfg);
        assert!(gp.gate_db <= gp.target_db - 2.0, "gate={} target={}", gp.gate_db, gp.target_db);

        assert_eq!(AgcState::boost_scalar_capped(0.4, 24.0, 0.5), 0.5);
        assert!(AgcState::boost_scalar_capped(0.3, 6.0, 0.9) > 0.3);

        // Verify tiny 2 ms packets remain exact without float subtraction drift.
        let mut tiny_win = LufsWindow::new(48_000, 300);
        for _ in 0..400 {
            tiny_win.push_block(96.0 * 0.25, 96);
        }
        assert!((tiny_win.rms_linear() - 0.5).abs() < 0.01);
        for _ in 0..300 {
            tiny_win.push_block(0.0, 96);
        }
        assert_eq!(tiny_win.rms_linear(), 0.0);

        assert_eq!(format_agc_status(true, -10.0, -50.0, 0.0, false), "Звук выключен");
        assert_eq!(format_agc_status(false, -60.0, -50.0, 0.0, false), "Ждет звук...");
        assert_eq!(format_agc_status(false, -8.0, -50.0, -6.2, false), "Прижато (-6 дБ)");
        assert_eq!(format_agc_status(false, -25.0, -50.0, 4.7, false), "Усилено (+5 дБ)");
        assert_eq!(format_agc_status(false, -16.0, -50.0, 0.1, true), "In range (0 dB)");
    }

    #[test]
    fn loud_spike_then_silence_then_quiet_speech_does_not_duck() {
        let params = AgcParams::default();
        let mut st = AgcState::default();
        st.start("dev".to_string(), -16.0, 0.4, params.target_db);
        // Loud passage pushes env_db high and ducks gain_db sharply.
        for _ in 0..40 {
            st.step_lufs(-3.0, -1.0, 25.0, &params);
        }
        assert!(st.env_db > -8.0 && st.gain_db < -6.0);
        // Long silence returns BOTH gain_db and env_db cleanly toward rest/target.
        for _ in 0..240 {
            st.step_lufs(-120.0, -120.0, 25.0, &params);
        }
        assert!(st.gain_db.abs() < 0.1, "gain_db={}", st.gain_db);
        assert!(st.env_db <= params.target_db + 0.5, "stale env_db={}", st.env_db);
        // Quiet speech below target must NOT trigger ducking.
        for _ in 0..20 {
            st.step_lufs(-26.0, -22.0, 25.0, &params);
        }
        assert_eq!(st.gain_db, 0.0, "quiet speech after pause was ducked: {}", st.gain_db);
    }

    #[test]
    fn estimate_ceiling_db_matches_realtek_taper_and_bounds() {
        // Realtek sample: -10.66 dB at scalar=0.488, max=0.0 dB, ceiling=0.80 (~-3.3 dB)
        let est = AgcState::estimate_ceiling_db(-10.66, 0.488, 0.0, 0.80);
        assert!(est > -4.0 && est < -2.5, "unexpected ceiling est={est}");
        assert_eq!(AgcState::estimate_ceiling_db(-10.66, 0.488, 0.0, 0.488), -10.66);
        assert_eq!(AgcState::estimate_ceiling_db(-10.66, 0.488, 0.0, 0.30), -10.66);
        assert_eq!(AgcState::estimate_ceiling_db(-10.66, 0.488, 0.0, 1.0), 0.0);
        assert_eq!(AgcState::estimate_ceiling_db(-40.0, 0.0, 0.0, 0.80), -40.0);
    }

    #[test]
    fn anti_windup_clamps_integrator_to_physical_actuator_bounds() {
        let mut params = AgcParams::default();
        params.target_db = -48.0;
        params.max_cut_db = 96.0;
        params.max_boost_db = 96.0;
        let mut st = AgcState::default();
        st.start("dev".to_string(), -20.0, 0.25, params.target_db);
        for _ in 0..80 {
            st.step_lufs_bounded(0.0, 0.0, 25.0, &params, 12.0, MAX_PHYSICAL_CUT_DB);
        }
        assert!(st.gain_db >= -MAX_PHYSICAL_CUT_DB - 0.001, "cut windup: {}", st.gain_db);
        assert!(format_agc_status(false, 0.0, params.gate_db, st.gain_db, false).contains("-40 дБ"));

        // Silence decay starts strictly from -40 dB (no -96 -> -40 windup lag).
        for _ in 0..20 {
            st.step_lufs_bounded(-120.0, -120.0, 25.0, &params, 12.0, MAX_PHYSICAL_CUT_DB);
        }
        assert!(st.gain_db > -39.0, "expected immediate decay from -40 dB, got {}", st.gain_db);

        // Boost side clamps strictly to reachable headroom (12 dB).
        params.target_db = -6.0;
        st.start("dev".to_string(), -12.0, 0.5, params.target_db);
        for _ in 0..120 {
            st.step_lufs_bounded(-42.0, -38.0, 25.0, &params, 12.0, MAX_PHYSICAL_CUT_DB);
        }
        assert!(st.gain_db <= 12.001 && st.gain_db > 11.0, "boost windup: {}", st.gain_db);
    }

    #[test]
    fn step_lufs_bounded_zero_reachable_cut_blocks_negative_windup() {
        let mut params = AgcParams::default();
        params.target_db = -40.0;
        params.max_cut_db = 40.0;
        let mut st = AgcState::default();
        st.start("dev".to_string(), -10.0, 0.5, params.target_db);
        for _ in 0..40 {
            st.step_lufs_bounded(0.0, 0.0, 25.0, &params, 0.0, 0.0);
        }
        assert!(st.gain_db >= 0.0, "expected no negative cut without leveler, got {}", st.gain_db);
    }

    #[test]
    fn kweight_channel_15_does_not_alias_channel_7() {
        let mut kw_a = KWeightFilter::new(48_000);
        let mut kw_b = KWeightFilter::new(48_000);
        for _ in 0..64 {
            let _ = kw_a.process_sample(15, 0.8);
        }
        let y_a = kw_a.process_sample(7, 0.0);
        let y_b = kw_b.process_sample(7, 0.0);
        assert_eq!(y_a, y_b, "channel 15 leaked state into channel 7");
    }

    #[test]
    fn lufs_window_clamps_giant_anomalous_block() {
        let mut win = LufsWindow::new(48_000, 300);
        win.push_block(1_250_000.0, 5_000_000);
        let rms = win.rms_linear();
        assert!(rms.is_finite() && (rms - 0.5).abs() < 0.01, "unexpected rms {rms}");
        // Following normal silent blocks must evict the clamped block cleanly within the window.
        for _ in 0..35 {
            win.push_block(0.0, 480);
        }
        assert!(win.rms_linear() < 0.01, "giant block lingered: {}", win.rms_linear());
    }
}
