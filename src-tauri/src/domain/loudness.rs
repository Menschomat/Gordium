use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use symphonia::core::audio::sample::Sample;
use symphonia::core::codecs::audio::{AudioDecoderOptions, CODEC_ID_NULL_AUDIO};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_OFFSET_LU: f64 = -10.0;
const BLOCK_DURATION_SECS: f64 = 0.4;
const BLOCK_HOP_SECS: f64 = 0.1;
const TRUE_PEAK_CEILING_DBTP: f64 = -1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessMeasurement {
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
}

#[derive(Debug)]
pub enum LoudnessError {
    Canceled,
    Failed(String),
}

impl From<String> for LoudnessError {
    fn from(value: String) -> Self {
        Self::Failed(value)
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, c: &BiquadCoeffs, x: f64) -> f64 {
        let y = c.b0 * x + c.b1 * self.x1 + c.b2 * self.x2 - c.a1 * self.y1 - c.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Computes the ITU-R BS.1770-4 Stage 1 (pre-filter high shelf) and Stage 2 (RLB high-pass)
/// K-weighting biquad coefficients for an arbitrary sample rate via the bilinear transform.
fn k_weighting_coeffs(sample_rate: u32) -> (BiquadCoeffs, BiquadCoeffs) {
    let fs = sample_rate as f64;
    let pi = std::f64::consts::PI;

    // Stage 1: Acoustic head-effect high shelf (ITU-R BS.1770-4 Annex 1).
    let f0_shelf = 1_681.974_450_955_533;
    let gain_db = 3.999_843_853_973_347;
    let q_shelf = 0.707_175_236_955_419_6;
    let k1 = (pi * f0_shelf / fs).tan();
    let vh = 10.0_f64.powf(gain_db / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0_1 = 1.0 + k1 / q_shelf + k1 * k1;
    let stage1 = BiquadCoeffs {
        b0: (vh + vb * k1 / q_shelf + k1 * k1) / a0_1,
        b1: 2.0 * (k1 * k1 - vh) / a0_1,
        b2: (vh - vb * k1 / q_shelf + k1 * k1) / a0_1,
        a1: 2.0 * (k1 * k1 - 1.0) / a0_1,
        a2: (1.0 - k1 / q_shelf + k1 * k1) / a0_1,
    };

    // Stage 2: Revised Low-frequency B-weighting (RLB) high-pass.
    let f0_hp = 38.135_470_876_024_44;
    let q_hp = 0.500_327_037_323_877_3;
    let k2 = (pi * f0_hp / fs).tan();
    let a0_2 = 1.0 + k2 / q_hp + k2 * k2;
    let stage2 = BiquadCoeffs {
        b0: 1.0 / a0_2,
        b1: -2.0 / a0_2,
        b2: 1.0 / a0_2,
        a1: 2.0 * (k2 * k2 - 1.0) / a0_2,
        a2: (1.0 - k2 / q_hp + k2 * k2) / a0_2,
    };

    (stage1, stage2)
}

#[inline]
fn channel_weight(channel_idx: usize, total_channels: usize) -> f64 {
    if total_channels > 3 && channel_idx >= 3 {
        1.41
    } else {
        1.0
    }
}

/// 4x oversampled cubic Hermite (Catmull-Rom) inter-sample peak estimate for a single sample step.
#[inline]
fn update_cubic_peak(peak: &mut f64, s0: f64, s1: f64, s2: f64, s3: f64) {
    let abs1 = s1.abs();
    if abs1 > *peak {
        *peak = abs1;
    }
    let abs2 = s2.abs();
    if abs2 > *peak {
        *peak = abs2;
    }
    // Exact upper-bound guard: Catmull-Rom weights satisfy sum(|w|) <= 1.25 for t in [0.25, 0.75].
    let local_max = s0.abs().max(abs1).max(abs2).max(s3.abs());
    if local_max * 1.25 <= *peak {
        return;
    }
    // Check 3 sub-sample phases (t = 0.25, 0.5, 0.75) between s1 and s2.
    let a0 = -0.5 * s0 + 1.5 * s1 - 1.5 * s2 + 0.5 * s3;
    let a1 = s0 - 2.5 * s1 + 2.0 * s2 - 0.5 * s3;
    let a2 = -0.5 * s0 + 0.5 * s2;
    let a3 = s1;
    for t in [0.25_f64, 0.5_f64, 0.75_f64] {
        let val = (((a0 * t + a1) * t + a2) * t + a3).abs();
        if val > *peak {
            *peak = val;
        }
    }
}

fn mean_square_to_lufs(mean_square: f64) -> f64 {
    if mean_square <= 1e-12 {
        return -120.0;
    }
    -0.691 + 10.0 * mean_square.log10()
}

/// Accumulates K-weighted channel energy into overlapping 400 ms gating blocks (100 ms hop)
/// and tracks 4x interpolated true peak across all channels.
struct LoudnessAccumulator {
    channels: usize,
    stage1: BiquadCoeffs,
    stage2: BiquadCoeffs,
    state1: Vec<BiquadState>,
    state2: Vec<BiquadState>,
    hist: Vec<[f64; 3]>,
    true_peak: f64,
    hop_len: usize,
    hop_pos: usize,
    hop_energy: f64,
    hop_energies: Vec<f64>,
    total_energy: f64,
    total_frames: u64,
}

impl LoudnessAccumulator {
    fn new(sample_rate: u32, channels: usize) -> Self {
        let (stage1, stage2) = k_weighting_coeffs(sample_rate.max(1));
        let hop_len = ((sample_rate as f64) * BLOCK_HOP_SECS).round().max(1.0) as usize;
        Self {
            channels,
            stage1,
            stage2,
            state1: vec![BiquadState::default(); channels],
            state2: vec![BiquadState::default(); channels],
            hist: vec![[0.0; 3]; channels],
            true_peak: 0.0,
            hop_len,
            hop_pos: 0,
            hop_energy: 0.0,
            hop_energies: Vec::new(),
            total_energy: 0.0,
            total_frames: 0,
        }
    }

    fn push_interleaved(&mut self, samples: &[f32]) {
        if self.channels == 2 {
            self.push_stereo(samples);
            return;
        }
        self.push_interleaved_generic(samples);
    }

    /// Register-friendly stereo fast-path avoiding per-sample heap indexing and channel-weight checks.
    fn push_stereo(&mut self, samples: &[f32]) {
        let s1 = self.stage1;
        let s2 = self.stage2;
        let mut l1 = self.state1[0];
        let mut r1 = self.state1[1];
        let mut l2 = self.state2[0];
        let mut r2 = self.state2[1];
        let mut hl = self.hist[0];
        let mut hr = self.hist[1];
        let mut true_peak = self.true_peak;
        let hop_len = self.hop_len;
        let mut hop_pos = self.hop_pos;
        let mut hop_energy = self.hop_energy;
        let mut total_energy = self.total_energy;
        let mut total_frames = self.total_frames;

        let (pairs, _) = samples.as_chunks::<2>();
        for pair in pairs {
            let xl = pair[0] as f64;
            let xr = pair[1] as f64;

            update_cubic_peak(&mut true_peak, hl[0], hl[1], hl[2], xl);
            hl[0] = hl[1];
            hl[1] = hl[2];
            hl[2] = xl;

            update_cubic_peak(&mut true_peak, hr[0], hr[1], hr[2], xr);
            hr[0] = hr[1];
            hr[1] = hr[2];
            hr[2] = xr;

            let yl = l2.process(&s2, l1.process(&s1, xl));
            let yr = r2.process(&s2, r1.process(&s1, xr));
            let frame_sq = yl * yl + yr * yr;

            hop_energy += frame_sq;
            total_energy += frame_sq;
            hop_pos += 1;
            total_frames += 1;
            if hop_pos == hop_len {
                self.hop_energies.push(hop_energy);
                hop_energy = 0.0;
                hop_pos = 0;
            }
        }

        self.state1[0] = l1;
        self.state1[1] = r1;
        self.state2[0] = l2;
        self.state2[1] = r2;
        self.hist[0] = hl;
        self.hist[1] = hr;
        self.true_peak = true_peak;
        self.hop_pos = hop_pos;
        self.hop_energy = hop_energy;
        self.total_energy = total_energy;
        self.total_frames = total_frames;
    }

    fn push_interleaved_generic(&mut self, samples: &[f32]) {
        let ch_count = self.channels;
        if ch_count == 0 {
            return;
        }
        let frames = samples.len() / ch_count;
        for f in 0..frames {
            let base = f * ch_count;
            let mut frame_weighted_sq = 0.0;
            for ch in 0..ch_count {
                let x = samples[base + ch] as f64;
                let h = &mut self.hist[ch];
                update_cubic_peak(&mut self.true_peak, h[0], h[1], h[2], x);
                h[0] = h[1];
                h[1] = h[2];
                h[2] = x;

                let y1 = self.state1[ch].process(&self.stage1, x);
                let y2 = self.state2[ch].process(&self.stage2, y1);
                frame_weighted_sq += channel_weight(ch, ch_count) * (y2 * y2);
            }
            self.hop_energy += frame_weighted_sq;
            self.total_energy += frame_weighted_sq;
            self.hop_pos += 1;
            self.total_frames += 1;
            if self.hop_pos == self.hop_len {
                self.hop_energies.push(self.hop_energy);
                self.hop_energy = 0.0;
                self.hop_pos = 0;
            }
        }
    }

    fn finish(self) -> LoudnessMeasurement {
        let true_peak_dbtp = 20.0 * self.true_peak.max(1e-10).log10();
        if self.total_frames == 0 {
            return LoudnessMeasurement {
                integrated_lufs: -120.0,
                true_peak_dbtp,
            };
        }

        let hops_per_block = (BLOCK_DURATION_SECS / BLOCK_HOP_SECS).round().max(1.0) as usize;
        if self.hop_energies.len() < hops_per_block {
            let mean_sq = self.total_energy / (self.total_frames as f64);
            return LoudnessMeasurement {
                integrated_lufs: mean_square_to_lufs(mean_sq),
                true_peak_dbtp,
            };
        }

        let block_frames = (self.hop_len * hops_per_block) as f64;
        let abs_gate_ms = 10.0_f64.powf((ABSOLUTE_GATE_LUFS + 0.691) / 10.0);

        let mut block_ms = Vec::with_capacity(self.hop_energies.len() - hops_per_block + 1);
        for window in self.hop_energies.windows(hops_per_block) {
            let sum: f64 = window.iter().sum();
            block_ms.push(sum / block_frames);
        }

        // First gate: absolute threshold (-70 LUFS).
        let mut abs_sum = 0.0;
        let mut abs_count = 0usize;
        for &ms in &block_ms {
            if ms >= abs_gate_ms {
                abs_sum += ms;
                abs_count += 1;
            }
        }
        if abs_count == 0 {
            return LoudnessMeasurement {
                integrated_lufs: -120.0,
                true_peak_dbtp,
            };
        }

        let ungated_lufs = mean_square_to_lufs(abs_sum / (abs_count as f64));
        let rel_gate_lufs = ungated_lufs + RELATIVE_GATE_OFFSET_LU;
        let rel_gate_ms = 10.0_f64.powf((rel_gate_lufs + 0.691) / 10.0);

        // Second gate: relative threshold (ungated - 10 LU).
        let mut rel_sum = 0.0;
        let mut rel_count = 0usize;
        for &ms in &block_ms {
            if ms >= abs_gate_ms && ms >= rel_gate_ms {
                rel_sum += ms;
                rel_count += 1;
            }
        }

        let integrated_lufs = if rel_count == 0 {
            ungated_lufs
        } else {
            mean_square_to_lufs(rel_sum / (rel_count as f64))
        };

        LoudnessMeasurement {
            integrated_lufs,
            true_peak_dbtp,
        }
    }
}

/// Computes ReplayGain 2.0 `(gain_db, peak_linear)` for a measured track against `target_lufs`.
/// When `prevent_clipping` is true, gain is capped so projected true peak stays at or below -1.0 dBTP.
pub fn compute_replaygain(
    measured: &LoudnessMeasurement,
    target_lufs: f64,
    prevent_clipping: bool,
) -> (f64, f64) {
    let raw_gain = target_lufs - measured.integrated_lufs;
    let gain_db = if prevent_clipping {
        let max_safe_gain = TRUE_PEAK_CEILING_DBTP - measured.true_peak_dbtp;
        raw_gain.min(max_safe_gain)
    } else {
        raw_gain
    };
    let peak_linear = 10.0_f64
        .powf(measured.true_peak_dbtp / 20.0)
        .clamp(1e-6, 10.0);
    (gain_db, peak_linear)
}

/// Measures EBU R128 / ITU-R BS.1770-4 integrated loudness (LUFS) and 4x interpolated
/// true peak (dBTP) for an audio file without modifying it.
pub fn analyze_file_loudness(
    path: &Path,
    cancel_flag: &AtomicBool,
) -> Result<LoudnessMeasurement, LoudnessError> {
    let file = File::open(path).map_err(|e| format!("Unable to open audio file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or corrupted audio stream: {e}"))?;

    let track = format
        .tracks()
        .iter()
        .find(|t| {
            t.codec_params
                .as_ref()
                .and_then(|cp| cp.audio())
                .is_some_and(|a| a.codec != CODEC_ID_NULL_AUDIO)
        })
        .ok_or_else(|| "No decodable audio track found.".to_owned())?;

    let audio_params = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .ok_or_else(|| "No decodable audio track found.".to_owned())?;

    let track_id = track.id;
    let sample_rate = audio_params.sample_rate.unwrap_or(44_100).max(1);
    let mut channels = audio_params
        .channels
        .as_ref()
        .map(|c| c.count())
        .unwrap_or(0);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio_params, &AudioDecoderOptions::default())
        .map_err(|e| format!("Unable to initialize decoder: {e}"))?;

    let mut accumulator: Option<LoudnessAccumulator> =
        (channels > 0).then(|| LoudnessAccumulator::new(sample_rate, channels));
    let mut sample_buf: Vec<f32> = Vec::new();

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(LoudnessError::Canceled);
        }
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(err) => return Err(LoudnessError::Failed(format!("Decode error: {err}"))),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => {
                return Err(LoudnessError::Failed(format!("Audio decode failed: {err}")));
            }
        };
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }
        if channels == 0 {
            channels = decoded.spec().channels().count().max(1);
            accumulator = Some(LoudnessAccumulator::new(sample_rate, channels));
        }
        sample_buf.resize(decoded.samples_interleaved(), f32::MID);
        decoded.copy_to_slice_interleaved(&mut sample_buf);
        if let Some(ref mut acc) = accumulator {
            acc.push_interleaved(&sample_buf);
        }
    }

    let acc = accumulator.ok_or_else(|| {
        LoudnessError::Failed("Audio file decoded zero playable frames.".to_owned())
    })?;
    if acc.total_frames == 0 {
        return Err(LoudnessError::Failed(
            "Audio file decoded zero playable frames.".to_owned(),
        ));
    }

    Ok(acc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_1khz_stereo_sine_at_minus_20_dbfs() {
        let sample_rate = 48_000u32;
        let frames = sample_rate as usize * 2;
        let amp = 0.1_f32; // -20 dBFS
        let mut buf = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let phase = 2.0 * std::f32::consts::PI * 1000.0 * (i as f32) / (sample_rate as f32);
            let s = amp * phase.sin();
            buf.push(s);
            buf.push(s);
        }

        let mut acc = LoudnessAccumulator::new(sample_rate, 2);
        acc.push_interleaved(&buf);
        let measured = acc.finish();

        // Stereo 1 kHz sine at -20 dBFS peak gives ~ -20.0 LUFS under BS.1770-4
        // (two channels at -23 dBFS RMS each = -20 dBFS combined).
        assert!(
            (-20.3..=-19.7).contains(&measured.integrated_lufs),
            "expected ~ -20.0 LUFS, got {:.3}",
            measured.integrated_lufs
        );
        assert!(
            (-20.2..=-19.8).contains(&measured.true_peak_dbtp),
            "expected ~ -20.0 dBTP, got {:.3}",
            measured.true_peak_dbtp
        );
    }

    #[test]
    fn compute_replaygain_respects_prevent_clipping_ceiling() {
        let hot = LoudnessMeasurement {
            integrated_lufs: -12.0,
            true_peak_dbtp: -0.5,
        };

        let (uncapped_gain, peak_linear) = compute_replaygain(&hot, -9.0, false);
        assert!((uncapped_gain - 3.0).abs() < 1e-6);
        assert!((peak_linear - 10.0_f64.powf(-0.5 / 20.0)).abs() < 1e-6);

        let (capped_gain, _) = compute_replaygain(&hot, -9.0, true);
        // Max safe gain to keep true peak <= -1.0 dBTP is -1.0 - (-0.5) = -0.5 dB.
        assert!((capped_gain - (-0.5)).abs() < 1e-6);

        let quiet = LoudnessMeasurement {
            integrated_lufs: -20.0,
            true_peak_dbtp: -14.0,
        };
        let (quiet_gain, _) = compute_replaygain(&quiet, -9.0, true);
        assert!((quiet_gain - 11.0).abs() < 1e-6);
    }

    #[test]
    fn stereo_fast_path_matches_generic_path() {
        let sample_rate = 48_000u32;
        let frames = sample_rate as usize;
        let mut buf = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = (i as f32) / (sample_rate as f32);
            let l = 0.35 * (2.0 * std::f32::consts::PI * 220.0 * t).sin();
            let r = 0.25 * (2.0 * std::f32::consts::PI * 1_100.0 * t).cos();
            buf.push(l);
            buf.push(r);
        }

        let mut fast = LoudnessAccumulator::new(sample_rate, 2);
        fast.push_interleaved(&buf);
        let fast_m = fast.finish();

        let mut generic = LoudnessAccumulator::new(sample_rate, 2);
        generic.push_interleaved_generic(&buf);
        let generic_m = generic.finish();

        assert!(
            (fast_m.integrated_lufs - generic_m.integrated_lufs).abs() < 1e-9,
            "lufs mismatch: fast={} generic={}",
            fast_m.integrated_lufs,
            generic_m.integrated_lufs
        );
        assert!(
            (fast_m.true_peak_dbtp - generic_m.true_peak_dbtp).abs() < 1e-9,
            "peak mismatch: fast={} generic={}",
            fast_m.true_peak_dbtp,
            generic_m.true_peak_dbtp
        );
    }
}
