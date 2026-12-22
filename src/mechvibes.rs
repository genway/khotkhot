//! Reads sound packs that were made for Mechvibes, in its first format and in the newer one.

use crate::keys;
use crate::library::decode;
use crate::pack::{Cuts, Recording, trim, unzip};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

const LONGEST_MS: f64 = 4000.0;

pub fn cuts(bytes: &[u8]) -> Option<Cuts> {
    let zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let place = zip.file_names().filter(|name| name.ends_with("config.json")).min_by_key(|name| name.len())?.to_owned();
    let text = unzip(bytes, &place)?;
    let config: Value = serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text)).ok()?;
    let folder = place.strip_suffix("config.json")?;

    let mut files: HashMap<String, Option<Recording>> = HashMap::new();
    let mut whole = |name: &str| files.entry(name.into()).or_insert_with(|| decode(&unzip(bytes, &format!("{folder}{name}"))?)).clone();
    let mut keys: HashMap<&str, [Vec<Arc<Recording>>; 2]> = HashMap::new();
    if let Some(definitions) = config["definitions"].as_object() {
        for (key, sound) in definitions {
            let (Some(name), Some(file)) = (new_name(key), sound["audio_file"].as_str().or(config["audio_file"].as_str())) else { continue };
            let Some(recording) = whole(file) else { continue };
            for (i, time) in sound["timing"].as_array()?.iter().take(2).enumerate() {
                let Some((start, end)) = time[0].as_f64().zip(time[1].as_f64()) else { continue };
                keys.entry(name).or_default()[i].extend(part(&recording, start, end - start));
            }
        }
    } else {
        let sound = config["sound"].as_str().unwrap_or_default();
        for (key, value) in config["defines"].as_object()? {
            let (code, up) = key.strip_suffix("-up").map_or((key.as_str(), false), |code| (code, true));
            let Some(name) = old_name(code) else { continue };
            let clip = match value {
                Value::String(file) => whole(file).and_then(|recording| part(&recording, 0.0, LONGEST_MS)),
                time => time[0].as_f64().zip(time[1].as_f64()).and_then(|(start, length)| part(&whole(sound)?, start, length)),
            };
            keys.entry(name).or_default()[up as usize].extend(clip);
        }
        // Some packs have a few files for all other keys, such as "GENERIC_R{0-4}.mp3".
        if config["key_define_type"] == "multi" {
            for (i, name) in [sound, config["soundup"].as_str().unwrap_or_default()].into_iter().enumerate() {
                let clips: Vec<_> = numbered(name).iter().filter_map(|name| part(&whole(name)?, 0.0, LONGEST_MS)).collect();
                keys.entry("default").or_default()[i].extend(clips);
            }
        }
    }
    // Keys that the pack does not mention sound like the home row.
    if keys.get("default").is_none_or(|[down, _]| down.is_empty()) {
        let mut some: Vec<&str> = ["a", "s", "d", "f", "j", "k", "l"].into_iter().filter(|key| keys.contains_key(key)).collect();
        if some.is_empty() {
            some.extend(keys.keys().filter(|key| **key != "default").min());
        }
        let both = [0, 1].map(|i| some.iter().filter_map(|key| keys[key][i].first().cloned()).collect());
        keys.insert("default", both);
    }
    Some(keys.into_iter().filter(|(_, [down, _])| !down.is_empty()).map(|(name, [down, up])| (name.into(), down, up)).collect())
}

/// None for silence, and for times outside the recording.
fn part(recording: &Recording, start_ms: f64, length_ms: f64) -> Option<Arc<Recording>> {
    let frame = |ms: f64| ((ms.max(0.0) * recording.rate as f64 / 1000.0) as usize).min(recording.frames());
    let (from, to) = (frame(start_ms), frame(start_ms + length_ms.min(LONGEST_MS)));
    (from < to).then(|| trim(&recording.slice(from, to), false)).flatten().map(Arc::new)
}

/// "R{0-2}.mp3" stands for R0.mp3, R1.mp3 and R2.mp3.
fn numbered(name: &str) -> Vec<String> {
    let range = name.split_once('{').and_then(|(before, rest)| {
        let (range, after) = rest.split_once('}')?;
        let (first, last) = range.split_once('-')?;
        Some((before, first.parse::<u8>().ok()?, last.parse::<u8>().ok()?, after))
    });
    match range {
        Some((before, first, last, after)) => (first..=last).take(20).map(|n| format!("{before}{n}{after}")).collect(),
        None => vec![name.into()],
    }
}

/// The first format has scan codes, with 0xE or 0xE0 before those of extended keys.
fn old_name(code: &str) -> Option<&'static str> {
    let code: u32 = code.parse().ok()?;
    match code >> 8 {
        0 => keys::name(code as u16),
        0xE | 0xE0 => keys::name(0x100 | code as u16 & 0xFF),
        _ => None,
    }
}

/// The newer format has the names that browsers use.
fn new_name(code: &str) -> Option<&'static str> {
    #[rustfmt::skip]
    const NAMES: [(&str, &str); 35] = [
        ("Escape", "esc"), ("Backquote", "`"), ("Minus", "-"), ("Equal", "="), ("Backspace", "backspace"), ("Tab", "tab"),
        ("BracketLeft", "["), ("BracketRight", "]"), ("Backslash", "\\"), ("CapsLock", "capsLock"), ("Semicolon", ";"),
        ("Quote", "'"), ("Enter", "enter"), ("ShiftLeft", "shiftLeft"), ("ShiftRight", "shiftRight"), ("Comma", ","),
        ("Period", "."), ("Slash", "/"), ("ControlLeft", "ctrlLeft"), ("AltLeft", "optionLeft"), ("AltRight", "optionRight"),
        ("MetaLeft", "command"), ("Space", "space"), ("ArrowUp", "arrUp"), ("ArrowDown", "arrDown"), ("ArrowLeft", "arrLeft"),
        ("ArrowRight", "arrRight"), ("Home", "home"), ("End", "end"), ("PageUp", "pgUp"), ("PageDown", "pgDn"),
        ("NumpadAdd", "+"), ("NumpadMultiply", "*"), ("ControlRight", "ctrlRight"), ("Delete", "delete"),
    ];
    let known = NAMES.iter().find(|(from, _)| *from == code).map(|(_, to)| *to);
    let plain = code.strip_prefix("Key").or(code.strip_prefix("Digit")).unwrap_or(code).to_lowercase();
    known.or_else(|| (1..0x59).filter_map(keys::name).find(|name| *name == plain))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A pack in a folder of its own, with a second of tone for every file.
    fn pack(config: &str, files: &[&str]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let tone: Vec<u8> = (0..16000).flat_map(|i| (if i / 20 % 2 == 0 { 9000i16 } else { -9000 }).to_le_bytes()).collect();
        let head = [b"RIFF".as_slice(), &32036u32.to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0]].concat();
        let wav = [&head[..], &16000u32.to_le_bytes(), &32000u32.to_le_bytes(), [2, 0, 16, 0].as_slice(), b"data", &32000u32.to_le_bytes(), &tone].concat();
        zip.start_file("My pack/config.json", options).unwrap();
        zip.write_all(config.as_bytes()).unwrap();
        for file in files {
            zip.start_file(format!("My pack/{file}"), options).unwrap();
            zip.write_all(&wav).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn lengths(cuts: Option<Cuts>) -> HashMap<String, (Vec<usize>, Vec<usize>)> {
        let ms = |list: Vec<Arc<Recording>>| list.iter().map(|clip| clip.frames() / 16).collect();
        cuts.unwrap().into_iter().map(|(name, down, up)| (name, (ms(down), ms(up)))).collect()
    }

    #[test]
    fn every_format_gives_its_keys() {
        let one = r#"{"key_define_type":"single","sound":"a.wav","defines":{"30":[100,50],"57416":[0,900000],"3613":[1,1],"57":null,"31":[5000,9]}}"#;
        let keys = lengths(cuts(&pack(one, &["a.wav"])));
        assert_eq!((&keys["a"].0, &keys["arrUp"].0, &keys["default"].0), (&vec![50], &vec![1000], &vec![50]));
        assert!(!keys.contains_key("space") && !keys.contains_key("s"), "silent keys use the default");

        let many = r#"{"key_define_type":"multi","sound":"R{0-1}.wav","soundup":"up.wav","defines":{"28":"e.wav","28-up":"up.wav","14":"gone.wav"}}"#;
        let keys = lengths(cuts(&pack(many, &["R0.wav", "R1.wav", "up.wav", "e.wav"])));
        assert_eq!(keys["default"], (vec![1000, 1000], vec![1000]));
        assert_eq!((&keys["enter"], keys.len()), (&(vec![1000], vec![1000]), 2));

        let new = r#"{"audio_file":"a.wav","definitions":{"KeyQ":{"timing":[[10.5,60.5],[100,120]]},"Digit7":{"timing":[[0,30]],"audio_file":null},"F5":{"timing":[[0,40]]},"Fn":{"timing":[[0,9]]}}}"#;
        let keys = lengths(cuts(&pack(new, &["a.wav"])));
        assert_eq!((&keys["q"], &keys["7"].0, &keys["f5"].0, keys.len()), (&(vec![50], vec![20]), &vec![30], &vec![40], 4));
        for broken in ["", "{}", r#"{"defines":[]}"#, r#"{"defines":{}}"#, r#"{"definitions":{"KeyA":{}}}"#, r#"{"definitions":{"KeyA":{"timing":[[-5,"x"]]}}}"#] {
            assert!(cuts(&pack(broken, &["a.wav"])).is_none_or(|keys| keys.is_empty()), "{broken}");
        }
    }
}
