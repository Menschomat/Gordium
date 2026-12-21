use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

use base64::Engine;
use serde::Deserialize;

const USER_AGENT: &str = "Gordium/0.1.0 (desktop DJ library tool)";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_ARTWORK_BYTES: usize = 512 * 1024;
const ALLOWED_SC_HOSTS: &[&str] = &[
    "soundcloud.com",
    "www.soundcloud.com",
    "m.soundcloud.com",
    "on.soundcloud.com",
];

static SC_AGENT: OnceLock<ureq::Agent> = OnceLock::new();

fn sc_agent() -> &'static ureq::Agent {
    SC_AGENT.get_or_init(|| {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .build();
        ureq::Agent::new_with_config(config)
    })
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            other => {
                out.push('%');
                out.push_str(&format!("{other:02X}"));
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct SoundCloudTrackSync {
    pub canonical_url: String,
    pub title: String,
    pub artist: String,
    pub artwork_bytes: Option<Vec<u8>>,
    pub artwork_mime: Option<String>,
    pub artwork_data_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OEmbedResponse {
    title: String,
    author_name: String,
    thumbnail_url: Option<String>,
}

pub fn validate_soundcloud_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("SoundCloud URL is empty or too long.".to_owned());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("SoundCloud URL contains invalid characters.".to_owned());
    }
    let rest = trimmed
        .strip_prefix("https://")
        .ok_or_else(|| "Only https:// SoundCloud links are supported.".to_owned())?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..host_end];
    if authority.contains('@') || authority.contains(':') {
        return Err("SoundCloud URL authority is not allowed.".to_owned());
    }
    let host = authority.to_ascii_lowercase();
    if !ALLOWED_SC_HOSTS.contains(&host.as_str()) {
        return Err("URL must be a soundcloud.com link.".to_owned());
    }
    // Strip tracking query params (?si=...) and fragments for canonical storage.
    let without_query_or_frag = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    let path_after_host = &rest[host_end..];
    if path_after_host.is_empty() || path_after_host == "/" {
        return Err("SoundCloud link must point to a specific track.".to_owned());
    }
    Ok(without_query_or_frag.to_owned())
}

pub fn validate_sndcdn_artwork_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return false;
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..host_end];
    if authority.contains('@') || authority.contains(':') {
        return false;
    }
    let host = authority.to_ascii_lowercase();
    host.ends_with(".sndcdn.com")
}

pub fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0..3] == [0xFF, 0xD8, 0xFF] {
        return Some("image/jpeg");
    }
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1A\n" {
        return Some("image/png");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

pub fn parse_oembed_title_artist(oembed_title: &str, author_name: &str) -> (String, String) {
    let author = author_name.trim();
    let mut cleaned = oembed_title.trim();

    if !author.is_empty() {
        let suffix = format!(" by {author}");
        if cleaned.len() > suffix.len() {
            let tail_start = cleaned.len() - suffix.len();
            if cleaned.is_char_boundary(tail_start)
                && cleaned[tail_start..].eq_ignore_ascii_case(&suffix)
            {
                cleaned = cleaned[..tail_start].trim();
            }
        }
    }

    for sep in [" - ", " — ", " – "] {
        if let Some((left, right)) = cleaned.split_once(sep) {
            let left = left.trim();
            let right = right.trim();
            if !left.is_empty() && !right.is_empty() {
                return (left.to_owned(), right.to_owned());
            }
        }
    }

    (author.to_owned(), cleaned.to_owned())
}

fn fetch_artwork(thumbnail_url: &str) -> Option<(Vec<u8>, String, String)> {
    if !validate_sndcdn_artwork_url(thumbnail_url) {
        return None;
    }
    let mut response = sc_agent()
        .get(thumbnail_url)
        .header("User-Agent", USER_AGENT)
        .call()
        .ok()?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take((MAX_ARTWORK_BYTES as u64) + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() || bytes.len() > MAX_ARTWORK_BYTES {
        return None;
    }
    let mime = detect_image_mime(&bytes)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let data_url = format!("data:{mime};base64,{encoded}");
    Some((bytes, mime.to_owned(), data_url))
}

pub fn fetch_soundcloud_oembed(raw_url: &str) -> Result<SoundCloudTrackSync, String> {
    let canonical_url = validate_soundcloud_url(raw_url)?;
    let endpoint = format!(
        "https://soundcloud.com/oembed?format=json&url={}",
        percent_encode(&canonical_url)
    );
    let mut response = sc_agent()
        .get(&endpoint)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| format!("SoundCloud lookup failed (offline or invalid link): {e}"))?;

    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Failed to read SoundCloud response: {e}"))?;

    let parsed: OEmbedResponse = serde_json::from_str(&body)
        .map_err(|e| format!("Failed to parse SoundCloud metadata: {e}"))?;

    let (artist, title) = parse_oembed_title_artist(&parsed.title, &parsed.author_name);
    if title.is_empty() {
        return Err("SoundCloud returned an empty track title.".to_owned());
    }

    let (artwork_bytes, artwork_mime, artwork_data_url) = parsed
        .thumbnail_url
        .as_deref()
        .and_then(fetch_artwork)
        .map(|(b, m, d)| (Some(b), Some(m), Some(d)))
        .unwrap_or((None, None, None));

    Ok(SoundCloudTrackSync {
        canonical_url,
        title,
        artist,
        artwork_bytes,
        artwork_mime,
        artwork_data_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_normalizes_soundcloud_urls() {
        let normalized = validate_soundcloud_url(
            "https://soundcloud.com/kalte-liebe/rosen-sind-rot?si=abc123#t=0:30",
        )
        .unwrap();
        assert_eq!(
            normalized,
            "https://soundcloud.com/kalte-liebe/rosen-sind-rot"
        );
        assert!(validate_soundcloud_url("https://on.soundcloud.com/xyz").is_ok());

        assert!(validate_soundcloud_url("http://soundcloud.com/a/b").is_err());
        assert!(validate_soundcloud_url("https://evil.example/a/b").is_err());
        assert!(validate_soundcloud_url("https://soundcloud.com@evil.example/a/b").is_err());
        assert!(validate_soundcloud_url("https://soundcloud.com/").is_err());
    }

    #[test]
    fn parses_oembed_title_and_artist_variants() {
        assert_eq!(
            parse_oembed_title_artist("Rosen Sind Rot by Kalte Liebe", "Kalte Liebe"),
            ("Kalte Liebe".to_owned(), "Rosen Sind Rot".to_owned())
        );
        assert_eq!(
            parse_oembed_title_artist("Kalte Liebe - Rosen Sind Rot by VNR", "VNR"),
            ("Kalte Liebe".to_owned(), "Rosen Sind Rot".to_owned())
        );
        assert_eq!(
            parse_oembed_title_artist("Plain Track", "Artist X"),
            ("Artist X".to_owned(), "Plain Track".to_owned())
        );
    }

    #[test]
    fn validates_sndcdn_artwork_hosts_and_magic_bytes() {
        assert!(validate_sndcdn_artwork_url(
            "https://i1.sndcdn.com/artworks-123-t500x500.jpg"
        ));
        assert!(!validate_sndcdn_artwork_url("http://i1.sndcdn.com/a.jpg"));
        assert!(!validate_sndcdn_artwork_url("https://evil.example/a.jpg"));

        assert_eq!(
            detect_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(
            detect_image_mime(b"\x89PNG\r\n\x1A\n\x00"),
            Some("image/png")
        );
        assert_eq!(
            detect_image_mime(b"RIFF\x00\x00\x00\x00WEBP"),
            Some("image/webp")
        );
        assert_eq!(detect_image_mime(b"not-an-image"), None);
    }
}
