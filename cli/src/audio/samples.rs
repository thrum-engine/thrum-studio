//! A file URL cannot fetch neighbouring WAVs into Web Audio. Keep a bounded, lossless
//! copy of the samples in the page for precise looping, with ordinary WAV playback
//! for large sessions. Only data from the engine's own preview files travels here.
use base64::{engine::general_purpose::STANDARD, write::EncoderWriter};
use flate2::{read::GzEncoder, Compression};
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

const LIMIT: u64 = 64 * 1024 * 1024;

// thrum_hearing::wav writes a 16-bit stereo PCM header and, for a game, a report
// before the data chunk. Keep paths and other diagnostic metadata out of the copy.
fn pcm(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.get(..4)? != b"RIFF"
        || bytes.get(8..16)? != b"WAVEfmt "
        || bytes.get(16..20)? != 16_u32.to_le_bytes()
        || bytes.get(20..22)? != 1_u16.to_le_bytes() // integer PCM
        || bytes.get(22..24)? != 2_u16.to_le_bytes()
        || bytes.get(24..28)? != 48_000_u32.to_le_bytes()
        || bytes.get(32..34)? != 4_u16.to_le_bytes() // bytes in a frame
        || bytes.get(34..36)? != 16_u16.to_le_bytes()
    {
        return None;
    }
    let mut chunks = &bytes[36..];
    loop {
        let tag = chunks.get(..4)?;
        let size = u32::from_le_bytes(chunks.get(4..8)?.try_into().ok()?) as usize;
        let tail = &chunks[8..];
        let chunk = tail.get(..size)?;
        if tag == b"data" {
            return (size > 0 && size.is_multiple_of(4)).then_some(chunk);
        }
        chunks = tail.get(size + size % 2..)?;
    }
}

pub(super) fn embed(dst: &mut impl Write, path: &Path, tracks: &[Value]) -> io::Result<()> {
    let files: Vec<_> = tracks
        .iter()
        .map(|track| {
            let stem = track["stem"].as_str().expect("a validated local stem");
            path.with_file_name(stem).with_extension("wav")
        })
        .collect();
    let mut available = LIMIT;
    for file in &files {
        let Some(left) = available.checked_sub(fs::metadata(file)?.len()) else {
            return Ok(());
        };
        available = left;
    }
    for (index, file) in files.iter().enumerate() {
        let wav = fs::read(file)?;
        let Some(pcm) = pcm(&wav) else { continue };
        write!(
            dst,
            r#"<script type="application/octet-stream" id="pcm-{index}">"#
        )?;
        let mut encoded = EncoderWriter::new(&mut *dst, &STANDARD);
        io::copy(&mut GzEncoder::new(pcm, Compression::fast()), &mut encoded)?;
        encoded.finish()?;
        drop(encoded);
        writeln!(dst, "</script>")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_stereo_frames_and_skips_a_padded_report() {
        let mut bytes =
            b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0"
                .to_vec();
        bytes.extend(b"info\x03\0\0\0abc\0data\x04\0\0\0\x01\x02\x03\x04");
        assert_eq!(pcm(&bytes), Some([1, 2, 3, 4].as_slice()));
        for n in 0..bytes.len() {
            assert!(pcm(&bytes[..n]).is_none());
        }
        bytes[22] = 1;
        assert!(pcm(&bytes).is_none());
    }
}
