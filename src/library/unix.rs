//! What Linux and the Mac do with files: their dialogs and trash, downloads, and sounds in many formats.

use super::{LONGEST, TYPES};
use crate::pack::Recording;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::fs;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::io::MediaSourceStream;
use symphonia::default::{get_codecs, get_probe};
use windows::Win32::Foundation::HWND;

/// The folder that has a folder for each program.
pub fn home() -> PathBuf {
    port::os::data()
}

/// Moves a file to the trash. Tests delete theirs.
pub fn recycle(file: &Path) {
    if cfg!(test) || !port::os::trash(file) {
        let _ = fs::remove_file(file);
    }
}

/// Asks the user for files. Empty when they cancel.
pub fn ask(_: HWND) -> Vec<PathBuf> {
    port::os::ask_files("Add your own sounds", "Sounds and sound packs", &TYPES)
}

/// Downloads a file into a folder, which is made when it is missing.
pub fn bring(from: &str, to: &Path) -> bool {
    let _ = to.parent().map(fs::create_dir_all);
    let mut command = Command::new("curl");
    command.args(["--fail", "--silent", "--location", "--proto", "=https", "--max-time", "600", "--output"]).arg(to).arg("--").arg(from);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.status().is_ok_and(|status| status.success())
}

pub fn decode(bytes: &[u8]) -> Option<Recording> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let mut found = get_probe().format(&Default::default(), source, &Default::default(), &Default::default()).ok()?;
    let track = found.format.default_track()?;
    let (id, format) = (track.id, track.codec_params.clone());
    let mut decoder = get_codecs().make(&format, &Default::default()).ok()?;
    let (mut samples, mut channels, mut rate) = (Vec::new(), 0, 0);
    while let Ok(packet) = found.format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        // A damaged part is left out.
        let Ok(part) = decoder.decode(&packet) else { continue };
        (channels, rate) = (part.spec().channels.count(), part.spec().rate);
        let mut whole = SampleBuffer::<i16>::new(part.capacity() as u64, *part.spec());
        whole.copy_interleaved_ref(part);
        samples.extend_from_slice(whole.samples());
        if samples.len() >= rate as usize * channels * LONGEST {
            break;
        }
    }
    Some(Recording { samples, channels, rate })
}
