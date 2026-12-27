//! Sounds from outside the app: the ones that the user adds, and the ones that wait on the web.

use crate::pack::{Pack, Recording, read_wav};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::fs;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::Decoder;
use symphonia::core::formats::FormatReader;
use symphonia::core::io::MediaSourceStream;
use symphonia::default::codecs::VorbisDecoder;
use symphonia::default::formats::OggReader;

#[cfg_attr(windows, path = "library/windows.rs")]
#[cfg_attr(unix, path = "library/unix.rs")]
mod files;

pub use files::{ask, bring, recycle};

/// Where `build.cmd <address>` put the sounds. Without an address, all of them are inside the app.
const WEB: Option<&str> = option_env!("KHOTKHOT_SOUNDS");
const APP: &str = if cfg!(test) { "KhotKhot.Test" } else { "KhotKhot" };
const TYPES: [&str; 8] = ["zip", "wav", "mp3", "m4a", "aac", "flac", "ogg", "wma"];

/// In seconds. A pack holds all of its keys in a few minutes at most.
const LONGEST: usize = 300;

pub fn folder(name: &str) -> PathBuf {
    files::home().join(APP).join(name)
}

/// The files that the user has added.
pub fn added() -> Vec<PathBuf> {
    let files = fs::read_dir(folder("Sounds")).into_iter().flatten().flatten().map(|entry| entry.path());
    files.filter(|file| is_sound(file)).collect()
}

fn is_sound(file: &Path) -> bool {
    let kind = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    TYPES.contains(&kind.as_str())
}

/// Copies a file that the app can play into the user's sounds. Returns the copy, or None for any other file.
pub fn add(file: &Path) -> Option<PathBuf> {
    Pack::open(file).filter(|_| is_sound(file))?;
    let (bytes, folder) = (fs::read(file).ok()?, folder("Sounds"));
    fs::create_dir_all(&folder).ok()?;
    let (name, kind) = (file.file_stem()?.to_str()?, file.extension()?.to_str()?);
    // Another sound may have the same name.
    for n in 1.. {
        let copy = folder.join(if n == 1 { format!("{name}.{kind}") } else { format!("{name} ({n}).{kind}") });
        match fs::read(&copy) {
            Ok(there) if there == bytes => return Some(copy),
            Ok(_) => {}
            Err(_) => return fs::write(&copy, &bytes).is_ok().then_some(copy),
        }
    }
    None
}

pub fn download(id: &str) -> PathBuf {
    folder("Downloads").join(format!("{id}.zip"))
}

/// Brings a sound from the web. False without a connection, or when something else arrives.
pub fn fetch(id: &str) -> bool {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let Some(web) = WEB else { return false };
    let file = download(id);
    let part = file.with_extension(format!("{}.part", COUNT.fetch_add(1, Relaxed)));
    let arrived = bring(&format!("{}/{id}.zip", web.trim_end_matches('/')), &part);
    let whole = arrived && fs::read(&part).is_ok_and(|bytes| Pack::read(id, &bytes).is_some()) && fs::rename(&part, &file).is_ok();
    let _ = fs::remove_file(part);
    whole
}

/// Reads any sound that the system can play, and Ogg Vorbis, which Windows cannot. Most Mechvibes packs use that.
pub fn decode(bytes: &[u8]) -> Option<Recording> {
    if bytes.starts_with(b"OggS") {
        return decode_ogg(bytes);
    }
    let usable = |recording: &Recording| !recording.samples.is_empty() && recording.channels > 0 && recording.rate >= 8000;
    read_wav(bytes).or_else(|| files::decode(bytes).filter(usable))
}

fn decode_ogg(bytes: &[u8]) -> Option<Recording> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let mut reader = OggReader::try_new(source, &Default::default()).ok()?;
    let format = reader.default_track()?.codec_params.clone();
    let (channels, rate) = (format.channels?.count(), format.sample_rate?);
    if channels == 0 || !(8000..=384_000).contains(&rate) {
        return None;
    }
    let mut decoder = VorbisDecoder::try_new(&format, &Default::default()).ok()?;
    let mut samples = Vec::new();
    // A file that breaks off keeps what came before.
    while let (true, Ok(packet)) = (samples.len() < rate as usize * channels * LONGEST, reader.next_packet()) {
        if let Ok(part) = decoder.decode(&packet) {
            let mut whole = SampleBuffer::<i16>::new(part.capacity() as u64, *part.spec());
            whole.copy_interleaved_ref(part);
            samples.extend(whole.samples());
        }
    }
    (!samples.is_empty()).then_some(Recording { samples, channels, rate })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn added_sounds_are_copied_once_and_go_to_the_recycle_bin() {
        let place = std::env::temp_dir().join(format!("khotkhot-{}", std::process::id()));
        fs::create_dir_all(&place).unwrap();
        // A short tone as a wav file of 8 bits, which only Windows reads.
        let tone = |step: usize| -> Vec<u8> {
            let data: Vec<u8> = (0..4000).map(|i| if i / step % 2 == 0 { 200 } else { 56 }).collect();
            let head = [b"RIFF".as_slice(), &4036u32.to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0]].concat();
            [&head[..], &16000u32.to_le_bytes(), &16000u32.to_le_bytes(), [1, 0, 8, 0].as_slice(), b"data", &4000u32.to_le_bytes(), &data].concat()
        };
        let (sound, other, text) = (place.join("Khot test.wav"), place.join("b").join("Khot test.wav"), place.join("Notes.mp3"));
        fs::create_dir_all(other.parent().unwrap()).unwrap();
        fs::write(&sound, tone(20)).unwrap();
        fs::write(&other, tone(30)).unwrap();
        fs::write(&text, "not a sound").unwrap();

        let decoded = decode(&tone(20)).unwrap();
        assert_eq!((decoded.channels, decoded.rate, decoded.samples.len()), (1, 16000, 4000));
        assert!(add(&text).is_none() && Pack::open(&place).is_none());
        let first = add(&sound).unwrap();
        assert_eq!(add(&sound).as_ref(), Some(&first), "the same sound again");
        assert_eq!(add(&first).as_ref(), Some(&first), "a sound that is already there");
        let second = add(&other).unwrap();
        assert!(second != first && fs::read(&second).unwrap() == tone(30));
        assert!(added().contains(&first) && added().contains(&second));
        recycle(&first);
        recycle(&second);
        assert!(!first.exists() && !second.exists() && sound.exists());
        fs::remove_dir_all(place).unwrap();
    }
}
