//! Reads the original recordings with the same cuts and fades as scripts/packs.js.

use crate::{library, mechvibes};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The types of sound, in the order of the keyboard list.
pub const KINDS: [&str; 11] =
    ["Clicky", "Tactile", "Thocky", "Creamy", "Smooth", "Soft", "Retro", "Buttons", "Fun", "Memes", "My sounds"];
/// The type of everything that the user adds.
pub const MINE: usize = KINDS.len() - 1;
/// The sound of the first start. It is always inside the app.
pub const FIRST: &str = "cherry-mx-black-abs";
/// No pack or sound file comes near this size.
const LARGEST: u64 = 64 << 20;

/// Every keyboard that comes with the app, listed by build.rs: its id, name, type, size, and the archive itself unless it
/// waits on the web.
type Listed = (&'static str, &'static str, &'static str, u32, Option<&'static [u8]>);
static LIST: &[Listed] = include!(concat!(env!("OUT_DIR"), "/sounds.rs"));

/// A keyboard that the user can choose.
pub struct Voice {
    pub id: String,
    pub name: String,
    /// An index into `KINDS`.
    pub kind: usize,
    source: Source,
    /// The size in bytes of a sound that is still on the web.
    pub away: Option<u32>,
}

enum Source {
    Inside(&'static [u8]),
    File(PathBuf),
}

impl Voice {
    /// None for a file that is missing or damaged.
    pub fn load(&self) -> Option<Pack> {
        match &self.source {
            Source::Inside(bytes) => Pack::read(&self.id, bytes),
            Source::File(file) => Pack::open(file),
        }
    }

    pub fn file(&self) -> Option<&Path> {
        if let Source::File(file) = &self.source { Some(file) } else { None }
    }
}

/// All keyboards, sorted by type and name. The user's own are last, so the others keep their places.
pub fn voices() -> Vec<Voice> {
    let known = LIST.iter().map(|&(id, name, kind, size, bytes)| {
        let source = bytes.map_or_else(|| Source::File(library::download(id)), Source::Inside);
        let away = matches!(&source, Source::File(file) if !file.exists()).then_some(size);
        let kind = KINDS.iter().position(|name| *name == kind).expect("known type");
        Voice { id: id.into(), name: name.into(), kind, source, away }
    });
    let added = library::added().into_iter().map(|file| {
        let text = |part: Option<&OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
        Voice { id: format!("my:{}", text(file.file_name())), name: text(file.file_stem()), kind: MINE, source: Source::File(file), away: None }
    });
    let mut voices: Vec<Voice> = known.chain(added).collect();
    voices.sort_by_cached_key(|voice| (voice.kind, voice.name.to_lowercase()));
    voices
}

/// Interleaved PCM as recorded.
#[derive(Clone)]
pub struct Recording {
    pub samples: Vec<i16>,
    pub channels: usize,
    pub rate: u32,
}

impl Recording {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels
    }

    pub fn slice(&self, from: usize, to: usize) -> Recording {
        Recording { samples: self.samples[from * self.channels..to * self.channels].to_vec(), ..*self }
    }

    /// Every pack is mono, or stereo with two nearly identical channels.
    fn mono(&self) -> Vec<i16> {
        let mix = |frame: &[i16]| (frame.iter().map(|x| *x as i32).sum::<i32>() / frame.len() as i32) as i16;
        self.samples.chunks_exact(self.channels).map(mix).collect()
    }
}

pub struct Clip {
    pub samples: Vec<i16>,
    pub rate: u32,
}

pub struct Key {
    pub down: Vec<Arc<Clip>>,
    pub up: Vec<Arc<Clip>>,
}

pub struct Pack {
    keys: HashMap<String, Key>,
    /// Gain that brings this pack to the same loudness as the others.
    level: f32,
    /// The loudness of its usual keys.
    typical: f32,
}

impl Pack {
    #[cfg(test)]
    pub fn load(id: &str) -> Pack {
        voices().iter().find(|voice| voice.id == id).and_then(Voice::load).expect("known pack")
    }

    /// Reads a pack for this app or for Mechvibes, or one sound for all keys.
    pub fn open(file: &Path) -> Option<Pack> {
        fs::metadata(file).ok().filter(|about| about.is_file() && about.len() < LARGEST)?;
        let (name, bytes) = (file.file_stem()?.to_str()?, fs::read(file).ok()?);
        let open = || match bytes.starts_with(b"PK") {
            true => Pack::read(name, &bytes).or_else(|| Pack::build(mechvibes::cuts(&bytes)?)),
            false => Pack::build(vec![("default".into(), vec![Arc::new(shorten(&library::decode(&bytes)?)?)], Vec::new())]),
        };
        // The Ogg reader panics when a file was made to confuse it.
        std::panic::catch_unwind(open).ok().flatten()
    }

    /// Reads a pack in this app's own format.
    pub fn read(id: &str, bytes: &[u8]) -> Option<Pack> {
        Pack::build(cuts(id, bytes)?)
    }

    fn build(cuts: Cuts) -> Option<Pack> {
        // Fallback keys share recordings. Keep one copy of each.
        let mut clips: HashMap<*const Recording, Arc<Clip>> = HashMap::new();
        let mut share = |list: &[Arc<Recording>]| -> Vec<Arc<Clip>> {
            let mut convert = |cut: &Arc<Recording>| {
                let clip = clips.entry(Arc::as_ptr(cut)).or_insert_with(|| {
                    Arc::new(Clip { samples: cut.mono(), rate: cut.rate })
                });
                clip.clone()
            };
            list.iter().map(&mut convert).collect()
        };
        let keys: HashMap<String, Key> =
            cuts.iter().map(|(name, down, up)| (name.clone(), Key { down: share(down), up: share(up) })).collect();

        let strokes = &keys.get("default").filter(|key| !key.down.is_empty())?.down;
        let loudness = strokes.iter().map(|clip| loudness(clip)).sum::<f32>() / strokes.len() as f32;
        Some(Pack { level: (TYPICAL_LOUDNESS / loudness).clamp(0.4, 2.5), typical: loudness, keys })
    }

    /// Gain for even loudness. Bigger keys may stay a little louder, but none should seem to be missing.
    pub fn gain(&self, press: &Clip) -> f32 {
        let relative = loudness(press) / self.typical;
        self.level * relative.clamp(0.75, 1.4) / relative
    }

    pub fn find(&self, key: Option<&str>) -> &Key {
        key.and_then(|key| self.keys.get(key)).unwrap_or_else(|| &self.keys["default"])
    }
}

/// Median of `loudness` across the packs.
const TYPICAL_LOUDNESS: f32 = 0.045;

/// RMS of the loudest 60 ms. That is the start of a keystroke, but other sounds may swell later.
fn loudness(clip: &Clip) -> f32 {
    let energy = |part: &[i16]| part.iter().map(|x| (*x as f32 / 32768.0).powi(2)).sum::<f32>();
    let loudest = clip.samples.chunks(clip.rate as usize * 60 / 1000).map(energy).fold(0.0, f32::max);
    (loudest / (clip.rate as f32 * 0.06)).sqrt()
}

/// The name of each key with its press and release recordings.
pub type Cuts = Vec<(String, Vec<Arc<Recording>>, Vec<Arc<Recording>>)>;

/// One file of a pack. No recording comes near the limit.
pub fn unzip(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    zip.by_name(name).ok()?.take(1 << 24).read_to_end(&mut data).ok()?;
    Some(data)
}

fn config(bytes: &[u8]) -> Option<serde_json::Value> {
    serde_json::from_slice(&unzip(bytes, "config.json")?).ok()
}

/// The trimmed press and release recordings of each key.
fn cuts(id: &str, bytes: &[u8]) -> Option<Cuts> {
    let config = config(bytes)?;
    // Mechvibes recordings hold the press and the release in one file.
    let combined = config["metadata"]["author"] == "mechvibes" && config["metadata"]["supportsKeyUp"] == false;

    let mut strokes: HashMap<String, (Arc<Recording>, Arc<Recording>)> = HashMap::new();
    let mut stroke = |path: &String| {
        if let Some(stroke) = strokes.get(path) {
            return Some(stroke.clone());
        }
        let mut clip = read_wav(&unzip(bytes, path)?)?;
        // Red PBT F6 has three strokes. The first ends before 300 ms.
        if id == "cherry-mx-red-pbt" && path == "64.wav" {
            clip = clip.slice(0, round(clip.rate as f64 * 0.3).min(clip.frames()));
        }
        let stroke = if combined {
            let (cut, release) = split_stroke(&clip.mono(), clip.rate)?;
            let (down, up) = (clip.slice(0, cut), clip.slice(release, clip.frames()));
            (Arc::new(trim(&down, true)?), Arc::new(trim(&up, false)?))
        } else {
            let whole = Arc::new(trim(&clip, false)?);
            (whole.clone(), whole)
        };
        strokes.insert(path.clone(), stroke.clone());
        Some(stroke)
    };

    let paths = |value: &serde_json::Value| -> Vec<String> {
        value.as_array().into_iter().flatten().filter_map(|path| Some(path.as_str()?.to_owned())).collect()
    };
    let mut keys = Vec::new();
    for (key, sound) in config["sounds"].as_object()? {
        // The packs were named on a Mac, where "del" is the Backspace key.
        let name = if key == "del" { "backspace" } else { key };
        let down = paths(&sound["down"]);
        let up = if combined { down.clone() } else { paths(&sound["up"]) };
        let down = down.iter().map(|path| Some(stroke(path)?.0)).collect::<Option<_>>()?;
        let up = up.iter().map(|path| Some(stroke(path)?.1)).collect::<Option<_>>()?;
        keys.push((name.to_owned(), down, up));
    }
    // Some packs give the plus of the number pad the sound of Backspace.
    let sounds = &config["sounds"];
    if sounds["+"]["down"] == sounds["del"]["down"] {
        keys.retain(|(name, ..)| name != "+");
    }
    Some(keys)
}

/// None unless the file is PCM16.
pub fn read_wav(wav: &[u8]) -> Option<Recording> {
    let short = |at: usize| Some(u16::from_le_bytes(wav.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?) as usize);
    let mut data = 12;
    while wav.get(data..data + 4)? != b"data" {
        data += 8 + long(data + 4)?.next_multiple_of(2);
    }
    let (channels, rate) = (short(22)? as usize, long(24)? as u32);
    if short(20)? != 1 || short(34)? != 16 || channels == 0 || !(8000..=384_000).contains(&rate) {
        return None;
    }
    let body = wav.get(data + 8..data + 8 + long(data + 4)?)?;
    Some(Recording { samples: body.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]])).collect(), channels, rate })
}

fn round(value: f64) -> usize {
    (value + 0.5) as usize
}

/// None for silence.
fn attack(samples: &[i16]) -> Option<usize> {
    let peak = samples.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0) as f64;
    samples.iter().position(|x| peak > 0.0 && x.unsigned_abs() as f64 >= peak * 0.08)
}

/// Finds the return strike after the initial click, then cuts in the quietest 8 ms before it.
fn split_stroke(samples: &[i16], rate: u32) -> Option<(usize, usize)> {
    let ms = rate as f64 / 1000.0;
    let onset = attack(samples)?;
    let mut strike = onset + round(55.0 * ms);
    if strike >= samples.len() {
        return None;
    }
    for i in strike..samples.len() {
        if samples[i].unsigned_abs() > samples[strike].unsigned_abs() {
            strike = i;
        }
    }
    let width = round(8.0 * ms);
    let start = onset + round(36.0 * ms);
    let square = |i: usize| (samples[i] as i64).pow(2);
    let (mut energy, mut minimum, mut cut) = (0, i64::MAX, 0);
    for i in start..strike {
        energy += square(i);
        if i >= start + width {
            energy -= square(i - width);
        }
        if i + 1 >= start + width && energy <= minimum {
            minimum = energy;
            cut = i - width / 2;
        }
    }
    (cut > 0).then(|| (cut, cut.max(strike - round(10.0 * ms))))
}

pub fn trim(raw: &Recording, split: bool) -> Option<Recording> {
    let attack = attack(&raw.mono())?;
    let rate = raw.rate as f64;
    let start = attack.saturating_sub(round(rate * 0.00065));
    let mut clip = raw.slice(start, raw.frames());
    let (frames, channels) = (clip.frames(), clip.channels);
    let fade_in = (attack - start).min(round(rate * 0.0005));
    let fade_out = (frames - (attack - start) - 1).min(round(rate * if split { 0.008 } else { 0.002 }));
    let mut scale = |at: usize, by: f64| clip.samples[at] = (clip.samples[at] as f64 * by) as i16;
    for i in 0..fade_in.max(fade_out) {
        for c in 0..channels {
            if i < fade_in {
                scale(i * channels + c, i as f64 / fade_in as f64);
            }
            if i < fade_out {
                let fade = (1.0 - (std::f64::consts::PI * i as f64 / fade_out as f64).cos()) / 2.0;
                scale((frames - i - 1) * channels + c, fade);
            }
        }
    }
    Some(clip)
}

/// Makes a file of any length fit for typing: without the silence before it, and without the hiss after it.
fn shorten(raw: &Recording) -> Option<Recording> {
    let clip = trim(raw, false)?;
    let clip = clip.slice(0, clip.frames().min(clip.rate as usize * 4));
    let block = clip.rate as usize / 100;
    let loudness = |part: &[i16]| part.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / part.len() as f64;
    let blocks: Vec<f64> = clip.mono().chunks(block).map(loudness).collect();
    let loudest = blocks.iter().copied().fold(0.0, f64::max);
    // 40 dB below the loudest part.
    let last = blocks.iter().rposition(|part| *part > loudest * 1e-4)?;
    let mut clip = clip.slice(0, clip.frames().min((last + 4) * block));
    let (frames, fade) = (clip.frames(), clip.frames().min(block * 3));
    for (i, frame) in clip.samples.chunks_exact_mut(clip.channels).rev().take(fade).enumerate() {
        frame.iter_mut().for_each(|x| *x = (*x as f64 * i as f64 / fade as f64) as i16);
    }
    (frames > 0).then_some(clip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clip_starts_promptly() {
        let voices = voices();
        assert!(voices.len() > 21 && voices.iter().any(|voice| voice.id == FIRST && matches!(voice.source, Source::Inside(_))));
        for voice in voices.iter().filter(|voice| voice.away.is_none() && voice.kind != MINE) {
            let (id, pack) = (&voice.id, voice.load().expect("intact pack"));
            for (name, key) in &pack.keys {
                assert!(!key.down.is_empty(), "{id} {name}");
                for clip in key.down.iter().chain(&key.up) {
                    let peak = clip.samples.iter().map(|x| x.unsigned_abs()).max().unwrap();
                    let attack = clip.samples.iter().position(|x| x.unsigned_abs() >= peak / 20).unwrap();
                    assert!(peak > 32 && attack * 1000 < 5 * clip.rate as usize, "{id} {name}");
                }
            }
            assert!(std::ptr::eq(pack.find(Some("no such key")), pack.find(None)));
            for clip in pack.keys.values().flat_map(|key| &key.down) {
                let relative = pack.gain(clip) * loudness(clip) / (pack.level * pack.typical);
                assert!((0.74..1.41).contains(&relative), "{id} {relative}");
            }
        }
    }

    #[test]
    fn damaged_files_are_refused() {
        let zip = LIST.iter().find(|voice| voice.0 == FIRST).unwrap().4.unwrap();
        assert!(Pack::read("a", zip).is_some() && Pack::read("a", &zip[..zip.len() / 2]).is_none());
        let wav = unzip(zip, config(zip).unwrap()["sounds"]["default"]["down"][0].as_str().unwrap()).unwrap();
        for length in 0..wav.len().min(2000) {
            assert!(read_wav(&wav[..length]).is_none());
        }
        // Damage anywhere may spoil the sound, but never the app.
        let small = LIST.iter().filter_map(|voice| voice.4).min_by_key(|bytes| bytes.len()).unwrap();
        for at in (0..small.len()).step_by(small.len() / 300 + 1) {
            let mut damaged = small.to_vec();
            damaged[at] ^= 0xff;
            let _ = Pack::read("a", &damaged).or_else(|| Pack::build(mechvibes::cuts(&damaged)?));
        }
        // Silence, a click with a long hiss after it, and a file that never ends.
        let sound = |samples: Vec<i16>| shorten(&Recording { samples, channels: 1, rate: 48000 }).map(|clip| clip.frames() / 48);
        let click = (0..144_000).map(|i| if i < 24000 { 0 } else if i < 28800 { 20000 } else { 30 - 60 * (i % 2) as i16 });
        assert_eq!((sound(vec![0; 9000]), sound(vec![1; 48]).is_some()), (None, true));
        assert!((100..160).contains(&sound(click.collect()).unwrap()) && sound(vec![5000; 960_000]) == Some(4000));
        let silent = Recording { samples: vec![0; 9000], channels: 1, rate: 48000 };
        assert!(trim(&silent, false).is_none() && split_stroke(&silent.samples, 48000).is_none());
        assert!(split_stroke(&[9000; 100], 48000).is_none(), "too short for a release");
    }
}
