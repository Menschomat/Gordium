use serde::{Deserialize, Serialize};

use super::model::{TrackAvailability, TrackRecord};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfile {
    pub id: String,
    pub name: String,
    pub manufacturer: String,
    pub source_title: String,
    pub source_url: String,
    pub checked_date: String,
    pub notes: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityVerdict {
    MeetsSpecs,
    NeedsReview,
    Unknown,
    Incompatible,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Review,
    Unknown,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleCheckResult {
    pub field: String,
    pub status: CheckStatus,
    pub observed: String,
    pub requirement: String,
    pub next_action: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackCompatibilityReport {
    pub track_id: String,
    pub player_id: String,
    pub verdict: CompatibilityVerdict,
    pub summary: String,
    pub checks: Vec<RuleCheckResult>,
    pub source_title: String,
    pub source_url: String,
    pub checked_date: String,
}

struct FormatLimits {
    supports_flac: bool,
    supports_alac: bool,
    pcm_sample_rates: &'static [u32],
    pcm_bit_depths: &'static [u16],
    mp3_sample_rates: &'static [u32],
    aac_sample_rates: &'static [u32],
    max_mp3_kbps: u32,
    min_mp3_kbps: u32,
    max_aac_kbps: u32,
    min_aac_kbps: u32,
}

pub fn built_in_profiles() -> Vec<PlayerProfile> {
    vec![
        PlayerProfile {
            id: "xdj-700".to_owned(),
            name: "XDJ-700".to_owned(),
            manufacturer: "Pioneer DJ".to_owned(),
            source_title: "XDJ-700 Operating Instructions — Playable Files".to_owned(),
            source_url: "https://www.pioneerdj.com/en/support/documents/player/xdj-700/".to_owned(),
            checked_date: "2026-12-20".to_owned(),
            notes:
                "No FLAC/ALAC support. PCM WAV/AIFF capped at 48 kHz / 24-bit (no 32-bit float)."
                    .to_owned(),
        },
        PlayerProfile {
            id: "xdj-1000mk2".to_owned(),
            name: "XDJ-1000MK2".to_owned(),
            manufacturer: "Pioneer DJ".to_owned(),
            source_title: "XDJ-1000MK2 Operating Instructions — Playable Files".to_owned(),
            source_url: "https://www.pioneerdj.com/en/support/documents/player/xdj-1000mk2/"
                .to_owned(),
            checked_date: "2026-12-20".to_owned(),
            notes: "Adds FLAC and ALAC support up to 48 kHz / 24-bit.".to_owned(),
        },
        PlayerProfile {
            id: "cdj-2000nxs2".to_owned(),
            name: "CDJ-2000NXS2".to_owned(),
            manufacturer: "Pioneer DJ".to_owned(),
            source_title: "CDJ-2000NXS2 Operating Instructions — Playable Files (USB/SD)"
                .to_owned(),
            source_url: "https://www.pioneerdj.com/en/support/documents/player/cdj-2000nxs2/"
                .to_owned(),
            checked_date: "2026-12-20".to_owned(),
            notes: "USB/SD supports FLAC/ALAC/WAV/AIFF up to 96 kHz / 24-bit (no 32-bit)."
                .to_owned(),
        },
        PlayerProfile {
            id: "cdj-3000".to_owned(),
            name: "CDJ-3000".to_owned(),
            manufacturer: "Pioneer DJ / AlphaTheta".to_owned(),
            source_title: "CDJ-3000 Specifications — Playable Files".to_owned(),
            source_url:
                "https://www.pioneerdj.com/en/product/player/cdj-3000/black/specifications/"
                    .to_owned(),
            checked_date: "2026-12-20".to_owned(),
            notes: "Supports MP3, AAC, WAV, AIFF, FLAC, ALAC up to 96 kHz / 24-bit (no 32-bit)."
                .to_owned(),
        },
    ]
}

fn limits_for_profile(profile_id: &str) -> Option<FormatLimits> {
    match profile_id {
        "xdj-700" => Some(FormatLimits {
            supports_flac: false,
            supports_alac: false,
            pcm_sample_rates: &[44_100, 48_000],
            pcm_bit_depths: &[16, 24],
            mp3_sample_rates: &[16_000, 22_050, 24_000, 32_000, 44_100, 48_000],
            aac_sample_rates: &[16_000, 22_050, 24_000, 32_000, 44_100, 48_000],
            min_mp3_kbps: 8,
            max_mp3_kbps: 320,
            min_aac_kbps: 16,
            max_aac_kbps: 320,
        }),
        "xdj-1000mk2" => Some(FormatLimits {
            supports_flac: true,
            supports_alac: true,
            pcm_sample_rates: &[44_100, 48_000],
            pcm_bit_depths: &[16, 24],
            mp3_sample_rates: &[16_000, 22_050, 24_000, 32_000, 44_100, 48_000],
            aac_sample_rates: &[16_000, 22_050, 24_000, 32_000, 44_100, 48_000],
            min_mp3_kbps: 8,
            max_mp3_kbps: 320,
            min_aac_kbps: 16,
            max_aac_kbps: 320,
        }),
        "cdj-2000nxs2" => Some(FormatLimits {
            supports_flac: true,
            supports_alac: true,
            pcm_sample_rates: &[44_100, 48_000, 88_200, 96_000],
            pcm_bit_depths: &[16, 24],
            mp3_sample_rates: &[16_000, 22_050, 24_000, 32_000, 44_100, 48_000],
            aac_sample_rates: &[16_000, 22_050, 24_000, 32_000, 44_100, 48_000],
            min_mp3_kbps: 8,
            max_mp3_kbps: 320,
            min_aac_kbps: 16,
            max_aac_kbps: 320,
        }),
        "cdj-3000" => Some(FormatLimits {
            supports_flac: true,
            supports_alac: true,
            pcm_sample_rates: &[44_100, 48_000, 88_200, 96_000],
            pcm_bit_depths: &[16, 24],
            mp3_sample_rates: &[32_000, 44_100, 48_000],
            aac_sample_rates: &[44_100, 48_000],
            min_mp3_kbps: 32,
            max_mp3_kbps: 320,
            min_aac_kbps: 16,
            max_aac_kbps: 320,
        }),
        _ => None,
    }
}

fn format_rates_list(rates: &[u32]) -> String {
    rates
        .iter()
        .map(|&r| {
            let khz = r as f64 / 1000.0;
            if khz.fract() == 0.0 {
                format!("{} kHz", khz as u32)
            } else {
                format!("{khz:.2} kHz")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn compatible_pcm_sample_rate(profile_id: &str, src_rate: u32) -> Option<u32> {
    let limits = limits_for_profile(profile_id)?;
    let allowed = &limits.pcm_sample_rates;
    if allowed.contains(&src_rate) {
        return Some(src_rate);
    }
    if src_rate == 96_000 && allowed.contains(&48_000) {
        return Some(48_000);
    }
    if src_rate == 88_200 && allowed.contains(&44_100) {
        return Some(44_100);
    }
    if src_rate.is_multiple_of(48_000) && allowed.contains(&48_000) {
        return Some(48_000);
    }
    if allowed.contains(&44_100) {
        return Some(44_100);
    }
    allowed.first().copied()
}

#[cfg(test)]
pub fn evaluate_track_for_player(
    track: &TrackRecord,
    profile_id: &str,
) -> Result<TrackCompatibilityReport, String> {
    let profile = built_in_profiles()
        .into_iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| format!("Unknown player profile: {profile_id}"))?;
    evaluate_track_with_profile(track, &profile)
}

pub fn evaluate_track_with_profile(
    track: &TrackRecord,
    profile: &PlayerProfile,
) -> Result<TrackCompatibilityReport, String> {
    let limits = limits_for_profile(&profile.id)
        .ok_or_else(|| format!("No rules configured for player: {}", profile.id))?;

    let mut checks = Vec::new();
    let container = track
        .detected_container
        .as_deref()
        .unwrap_or(track.format.as_str())
        .to_ascii_uppercase();
    let codec_upper = track.codec.as_deref().map(str::to_ascii_uppercase);

    // 1. Readability check
    if let TrackAvailability::Unreadable { ref reason } = track.availability {
        checks.push(RuleCheckResult {
            field: "Readability".to_owned(),
            status: CheckStatus::Fail,
            observed: format!("Unreadable: {reason}"),
            requirement: "Valid decodable audio stream".to_owned(),
            next_action: Some("Replace or re-download this file before playing.".to_owned()),
        });
    }

    // 2. Extension mismatch caution
    if track.extension_mismatch {
        checks.push(RuleCheckResult {
            field: "Container / Extension".to_owned(),
            status: CheckStatus::Review,
            observed: format!(
                "Extension .{} but header looks like {container}",
                track.format.to_ascii_lowercase()
            ),
            requirement: "File extension should match the actual container".to_owned(),
            next_action: Some("Test on deck or re-save with the matching container.".to_owned()),
        });
    }

    // 3. Container & codec support
    let is_pcm_like = matches!(container.as_str(), "WAV" | "AIFF" | "AIF")
        || matches!(codec_upper.as_deref(), Some("PCM"));
    let is_flac = container == "FLAC" || matches!(codec_upper.as_deref(), Some("FLAC"));
    let is_alac = matches!(codec_upper.as_deref(), Some("ALAC"));
    let is_mp3 = container == "MP3" || matches!(codec_upper.as_deref(), Some("MP3"));
    let is_aac = matches!(container.as_str(), "AAC" | "M4A")
        && !is_alac
        && matches!(codec_upper.as_deref(), Some("AAC") | None);

    if is_flac && !limits.supports_flac {
        checks.push(RuleCheckResult {
            field: "Format".to_owned(),
            status: CheckStatus::Fail,
            observed: "FLAC".to_owned(),
            requirement: format!("{} does not support FLAC playback", profile.name),
            next_action: Some("Convert to AIFF (16/24-bit, 44.1/48 kHz).".to_owned()),
        });
    } else if is_alac && !limits.supports_alac {
        checks.push(RuleCheckResult {
            field: "Codec".to_owned(),
            status: CheckStatus::Fail,
            observed: "ALAC (Apple Lossless in M4A)".to_owned(),
            requirement: format!("{} does not support ALAC playback", profile.name),
            next_action: Some("Convert to AIFF (16/24-bit, 44.1/48 kHz).".to_owned()),
        });
    } else if is_pcm_like || is_flac || is_alac || is_mp3 || is_aac {
        checks.push(RuleCheckResult {
            field: "Format".to_owned(),
            status: CheckStatus::Pass,
            observed: match codec_upper.as_deref() {
                Some(c) if c != container => format!("{container} ({c})"),
                _ => container.clone(),
            },
            requirement: format!("Supported by {}", profile.name),
            next_action: None,
        });
    } else {
        checks.push(RuleCheckResult {
            field: "Format".to_owned(),
            status: CheckStatus::Unknown,
            observed: container.clone(),
            requirement: format!("Verify whether {} supports {container}", profile.name),
            next_action: Some("Convert to AIFF or test physically on deck.".to_owned()),
        });
    }

    // 4. Sample rate check
    if let Some(sr) = track.sample_rate_hz {
        let allowed = if is_pcm_like || is_flac || is_alac {
            limits.pcm_sample_rates
        } else if is_mp3 {
            limits.mp3_sample_rates
        } else {
            limits.aac_sample_rates
        };
        let obs_khz = format!("{:.1} kHz", sr as f64 / 1000.0);
        if allowed.contains(&sr) {
            checks.push(RuleCheckResult {
                field: "Sample rate".to_owned(),
                status: CheckStatus::Pass,
                observed: obs_khz,
                requirement: format_rates_list(allowed),
                next_action: None,
            });
        } else {
            checks.push(RuleCheckResult {
                field: "Sample rate".to_owned(),
                status: CheckStatus::Fail,
                observed: obs_khz,
                requirement: format_rates_list(allowed),
                next_action: Some("Resample to 44.1 kHz or 48 kHz.".to_owned()),
            });
        }
    } else {
        checks.push(RuleCheckResult {
            field: "Sample rate".to_owned(),
            status: CheckStatus::Unknown,
            observed: "Unknown".to_owned(),
            requirement: format!("Documented rate limit for {}", profile.name),
            next_action: Some("Inspect track to read stream sample rate.".to_owned()),
        });
    }

    // 5. Bit depth check (PCM / FLAC / ALAC)
    if is_pcm_like || is_flac || is_alac {
        if let Some(bd) = track.bit_depth {
            if limits.pcm_bit_depths.contains(&bd) {
                checks.push(RuleCheckResult {
                    field: "Bit depth".to_owned(),
                    status: CheckStatus::Pass,
                    observed: format!("{bd}-bit"),
                    requirement: "16-bit or 24-bit".to_owned(),
                    next_action: None,
                });
            } else {
                checks.push(RuleCheckResult {
                    field: "Bit depth".to_owned(),
                    status: CheckStatus::Fail,
                    observed: format!("{bd}-bit"),
                    requirement: "16-bit or 24-bit (32-bit is not supported)".to_owned(),
                    next_action: Some("Convert to 16-bit or 24-bit AIFF.".to_owned()),
                });
            }
        } else {
            checks.push(RuleCheckResult {
                field: "Bit depth".to_owned(),
                status: CheckStatus::Unknown,
                observed: "Unknown".to_owned(),
                requirement: "16-bit or 24-bit".to_owned(),
                next_action: Some("Inspect track to read stream bit depth.".to_owned()),
            });
        }
    }

    // 6. Bitrate check (MP3 / AAC)
    if is_mp3 || is_aac {
        let (min_br, max_br) = if is_mp3 {
            (limits.min_mp3_kbps, limits.max_mp3_kbps)
        } else {
            (limits.min_aac_kbps, limits.max_aac_kbps)
        };
        if let Some(br) = track.bitrate_kbps {
            // Average bitrate headers can round 1–2 kbps above the 320 kbps MPEG-1 Layer III frame cap.
            let effective_max = if is_mp3 && track.bitrate_kind.as_deref() == Some("average") {
                max_br.saturating_add(2)
            } else {
                max_br
            };
            if br >= min_br && br <= effective_max {
                checks.push(RuleCheckResult {
                    field: "Bitrate".to_owned(),
                    status: CheckStatus::Pass,
                    observed: format!("{br} kbps"),
                    requirement: format!("{min_br}–{max_br} kbps"),
                    next_action: None,
                });
            } else {
                checks.push(RuleCheckResult {
                    field: "Bitrate".to_owned(),
                    status: CheckStatus::Fail,
                    observed: format!("{br} kbps"),
                    requirement: format!("{min_br}–{max_br} kbps"),
                    next_action: Some("Re-encode within the supported bitrate range.".to_owned()),
                });
            }
        } else {
            checks.push(RuleCheckResult {
                field: "Bitrate".to_owned(),
                status: CheckStatus::Unknown,
                observed: "Unknown".to_owned(),
                requirement: format!("{min_br}–{max_br} kbps"),
                next_action: Some("Inspect track to read bitrate.".to_owned()),
            });
        }
    }

    // Precedence: Incompatible > Unknown > NeedsReview > MeetsSpecs
    let has_fail = checks.iter().any(|c| c.status == CheckStatus::Fail);
    let has_unknown = checks.iter().any(|c| c.status == CheckStatus::Unknown);
    let has_review = checks.iter().any(|c| c.status == CheckStatus::Review);

    let (verdict, summary) = if has_fail {
        let first_fail = checks
            .iter()
            .find(|c| c.status == CheckStatus::Fail)
            .map(|c| format!("{}: {}", c.field, c.observed))
            .unwrap_or_else(|| "Unsupported stream property".to_owned());
        (CompatibilityVerdict::Incompatible, first_fail)
    } else if has_unknown {
        (
            CompatibilityVerdict::Unknown,
            "Missing stream details — inspect track before judging.".to_owned(),
        )
    } else if has_review {
        (
            CompatibilityVerdict::NeedsReview,
            "Documented checks pass, but an additional concern warrants deck testing.".to_owned(),
        )
    } else {
        (
            CompatibilityVerdict::MeetsSpecs,
            "All documented file checks pass (never guarantees physical deck playback).".to_owned(),
        )
    };

    Ok(TrackCompatibilityReport {
        track_id: track.id.clone(),
        player_id: profile.id.clone(),
        verdict,
        summary,
        checks,
        source_title: profile.source_title.clone(),
        source_url: profile.source_url.clone(),
        checked_date: profile.checked_date.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mp3_321_average_bitrate_rounding_passes_xdj700() {
        let track = TrackRecord {
            id: "t1".to_owned(),
            canonical_path: "/tmp/test.mp3".to_owned(),
            root_id: "r1".to_owned(),
            filename: "test.mp3".to_owned(),
            folder_path: "/tmp".to_owned(),
            title: None,
            artist: None,
            mix: None,
            release_album: None,
            label: None,
            year: None,
            bpm: None,
            musical_key: None,
            source_links: Vec::new(),
            playback_reports: Vec::new(),
            duration_secs: Some(200.0),
            format: "MP3".to_owned(),
            detected_container: Some("MP3".to_owned()),
            extension_mismatch: false,
            codec: Some("MP3".to_owned()),
            sample_rate_hz: Some(48_000),
            bit_depth: None,
            bitrate_kbps: Some(321),
            bitrate_kind: Some("average".to_owned()),
            channels: Some(2),
            has_artwork: false,
            integrated_lufs: None,
            true_peak_dbtp: None,
            replay_gain_db: None,
            legacy_artwork_data_url: None,
            original_genres: Vec::new(),
            previous_original_genres: None,
            source_tags_changed: false,
            approved_genre_id: None,
            swipe_deferred: false,
            availability: TrackAvailability::Available,
            file_size: 8_000_000,
            modified_ms: None,
        };
        let report = evaluate_track_for_player(&track, "xdj-700").expect("evaluation succeeds");
        assert_eq!(report.verdict, CompatibilityVerdict::MeetsSpecs);
    }
}
