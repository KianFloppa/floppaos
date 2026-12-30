//! Sound files in (WAV, MP3, FLAC, OGG, AIFF) and out (WAV; MP3 and others when FFmpeg is installed)

use crate::voice::Sample;
use std::io::Write;
use std::path::{Path, PathBuf};
use symphonia::core::{audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint};

pub const KINDS: [&str; 7] = ["wav", "mp3", "flac", "ogg", "aif", "aiff", "oga"];
pub fn is_sound(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.iter().any(|k| k.eq_ignore_ascii_case(e))) }
pub fn name(p: &str) -> String { Path::new(p).file_stem().map_or(p.into(), |n| n.to_string_lossy().into_owned()) }

pub fn read(path: &Path) -> Result<Sample, String> {
    let bad = |e: String| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy());
    let f = std::fs::File::open(path).map_err(|e| bad(e.to_string()))?;
    let mut hint = Hint::new();
    if let Some(e) = path.extension().and_then(|e| e.to_str()) { hint.with_extension(e); }
    let mut format = symphonia::default::get_probe().format(&hint, MediaSourceStream::new(Box::new(f), Default::default()), &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default()).map_err(|e| bad(e.to_string()))?.format;
    let track = format.default_track().ok_or_else(|| bad("no sound in it".into()))?;
    let (id, mut decoder) = (track.id, symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(|e| bad(e.to_string()))?);
    let (mut data, mut rate) = (vec![], 0);
    while let Ok(p) = format.next_packet() {
        if p.track_id() != id { continue }
        // a broken piece in the middle is left out
        let Ok(a) = decoder.decode(&p) else { continue };
        rate = a.spec().rate;
        let n = a.spec().channels.count().max(1);
        let mut b = SampleBuffer::<f32>::new(a.capacity() as u64, *a.spec());
        b.copy_interleaved_ref(a);
        data.extend(b.samples().chunks_exact(n).map(|c| [c[0], c[1.min(n - 1)]]));
        // 20 minutes are enough
        if data.len() > rate as usize * 1200 { break }
    }
    if data.is_empty() || rate == 0 { return Err(bad("no sound in it".into())) }
    Ok(Sample { rate: rate as f32, data })
}

/// 24 bit WAV
pub fn wav(path: &Path, data: &[[f32; 2]], rate: u32) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let n = data.len() as u32 * 6;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + n).to_le_bytes())?;
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 6).to_le_bytes())?;
    f.write_all(b"\x06\0\x18\0data")?;
    f.write_all(&n.to_le_bytes())?;
    for s in data.iter().flatten() { f.write_all(&((s.clamp(-1.0, 1.0) * 8_388_607.0) as i32).to_le_bytes()[..3])? }
    f.flush()
}
/// Writes what the ending of the name asks for
pub fn write(path: &Path, data: &[[f32; 2]], rate: u32) -> Result<(), String> {
    if path.extension().is_none_or(|e| e.eq_ignore_ascii_case("wav")) { return wav(path, data, rate).map_err(|e| e.to_string()) }
    let tmp = std::env::temp_dir().join(format!("floppa-beats-{}.wav", std::process::id()));
    wav(&tmp, data, rate).map_err(|e| e.to_string())?;
    let mut c = std::process::Command::new("ffmpeg");
    c.args(["-v", "error", "-nostdin", "-y", "-i"]).arg(&tmp);
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3")) { c.args(["-b:a", "320k"]); }
    let r = c.arg(path).output();
    let _ = std::fs::remove_file(&tmp);
    match r {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("FFmpeg could not write it").into()),
        Err(_) => Err("This kind of file needs FFmpeg, which is not installed. WAV works without it.".into()),
    }
}

/// Folders first, then sounds
pub fn list(dir: &Path) -> Vec<(PathBuf, bool)> {
    let mut l: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).filter_map(|p| { let d = p.is_dir(); (d || is_sound(&p)).then_some((p, d)) }).collect();
    l.sort_by_key(|(p, d)| (!d, p.file_name().map(|n| n.to_string_lossy().to_lowercase())));
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn written_and_read_again() {
        let p = std::env::temp_dir().join(format!("fb-{}.wav", std::process::id()));
        let d: Vec<[f32; 2]> = (0..5000).map(|i| [(i as f32 * 0.05).sin() * 0.7, -0.25]).collect();
        wav(&p, &d, 44100).unwrap();
        let s = read(&p).unwrap();
        assert_eq!((s.rate, s.data.len()), (44100.0, 5000));
        assert!(s.data.iter().zip(&d).all(|(a, b)| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5));
        std::fs::write(&p, "nothing").unwrap();
        assert!(read(&p).is_err());
        std::fs::remove_file(&p).unwrap();
    }
}
