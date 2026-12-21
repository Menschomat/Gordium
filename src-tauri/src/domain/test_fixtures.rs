use std::fs;
use std::path::Path;

use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::{Accessor, ItemKey, TagExt, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Tag, TagType};
use sha2::{Digest, Sha256};

/// Writes a valid 16-bit mono PCM RIFF/WAV file with a gentle sine wave.
pub fn write_wav(path: &Path, duration_secs: f32, freq_hz: f32, sample_rate: u32) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let num_samples = (duration_secs * sample_rate as f32) as usize;
    let data_len = (num_samples * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);

    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");

    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    bytes.extend_from_slice(&2u16.to_le_bytes()); // block align
    bytes.extend_from_slice(&16u16.to_le_bytes()); // bits per sample

    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());

    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let sample = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.25;
        let pcm = (sample * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }

    fs::write(path, bytes).unwrap();
}

/// Writes a valid 16-bit mono PCM AIFF file (big-endian) with a gentle sine wave.
pub fn write_aiff(path: &Path, duration_secs: f32, freq_hz: f32, sample_rate: u32) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let num_samples = (duration_secs * sample_rate as f32) as usize;
    let sound_data_bytes = (num_samples * 2) as u32;
    let comm_chunk_size = 18u32;
    let ssnd_chunk_size = 8 + sound_data_bytes;
    let form_size = 4 + (8 + comm_chunk_size) + (8 + ssnd_chunk_size);

    let mut bytes = Vec::with_capacity(8 + form_size as usize);
    bytes.extend_from_slice(b"FORM");
    bytes.extend_from_slice(&form_size.to_be_bytes());
    bytes.extend_from_slice(b"AIFF");

    // COMM chunk
    bytes.extend_from_slice(b"COMM");
    bytes.extend_from_slice(&comm_chunk_size.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes()); // channels
    bytes.extend_from_slice(&(num_samples as u32).to_be_bytes());
    bytes.extend_from_slice(&16u16.to_be_bytes()); // sample size
    // 80-bit IEEE 754 extended representation for 44100 or 22050 or 8000
    let ext: [u8; 10] = match sample_rate {
        44_100 => [0x40, 0x0e, 0xac, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        22_050 => [0x40, 0x0d, 0xac, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        _ => [0x40, 0x0b, 0xfa, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    };
    bytes.extend_from_slice(&ext);

    // SSND chunk
    bytes.extend_from_slice(b"SSND");
    bytes.extend_from_slice(&ssnd_chunk_size.to_be_bytes());
    bytes.extend_from_slice(&0u32.to_be_bytes()); // offset
    bytes.extend_from_slice(&0u32.to_be_bytes()); // blockSize

    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let sample = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.25;
        let pcm = (sample * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&pcm.to_be_bytes());
    }

    fs::write(path, bytes).unwrap();
}

/// Tags an existing WAV or AIFF fixture file with ID3v2 tags using Lofty (test-only helper).
pub fn tag_audio_file(
    path: &Path,
    title: Option<&str>,
    artist: Option<&str>,
    genres: &[&str],
    include_tiny_art: bool,
) {
    let mut tagged = Probe::open(path).unwrap().read().unwrap();
    let tag_type = TagType::Id3v2;
    if tagged.tag(tag_type).is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged.tag_mut(tag_type).unwrap();
    if let Some(t) = title {
        tag.set_title(t.to_owned());
    }
    if let Some(a) = artist {
        tag.set_artist(a.to_owned());
    }
    for g in genres {
        tag.push_unchecked(lofty::tag::TagItem::new(
            ItemKey::Genre,
            lofty::tag::ItemValue::Text((*g).to_owned()),
        ));
    }
    if include_tiny_art {
        // Minimal 1x1 PNG
        let png: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 8, 215, 99, 248, 207,
            192, 0, 0, 3, 1, 1, 0, 24, 221, 141, 176, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        tag.push_picture(
            Picture::unchecked(png.to_vec())
                .pic_type(PictureType::CoverFront)
                .mime_type(MimeType::Png)
                .build(),
        );
    }
    tag.save_to_path(path, WriteOptions::default()).unwrap();
}

pub fn sha256_file(path: &Path) -> String {
    let bytes = fs::read(path).unwrap();
    let digest = Sha256::digest(&bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}
