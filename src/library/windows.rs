//! What Windows does with files: its dialog, its recycle bin, downloads, and sounds in many formats.

use super::{LONGEST, TYPES};
use crate::pack::Recording;
use std::path::{Path, PathBuf};
use std::{env, fs, ptr, slice};
use windows::Win32::Foundation::HWND;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

/// The folder that has a folder for each program.
pub fn home() -> PathBuf {
    env::var_os("LOCALAPPDATA").unwrap_or_default().into()
}

/// Moves a file to the recycle bin. Tests delete theirs.
pub fn recycle(file: &Path) {
    let from: Vec<u16> = file.to_string_lossy().encode_utf16().chain([0, 0]).collect();
    // On its own thread, because this handles window messages while the app is busy.
    let work = std::thread::spawn(move || {
        let undo = if cfg!(test) { Default::default() } else { FOF_ALLOWUNDO };
        let flags = (undo | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16;
        let mut change = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: flags, ..Default::default() };
        unsafe { SHFileOperationW(&mut change) };
    });
    let _ = work.join();
}

/// Asks the user for files. Empty when they cancel.
pub fn ask(window: HWND) -> Vec<PathBuf> {
    let ask = || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
        dialog.SetTitle(w!("Add your own sounds"))?;
        let types = HSTRING::from(TYPES.map(|kind| format!("*.{kind}")).join(";"));
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Sounds and sound packs"), pszSpec: PCWSTR(types.as_ptr()) }])?;
        dialog.Show(window)?;
        let list = dialog.GetResults()?;
        let mut files = Vec::new();
        for i in 0..list.GetCount()? {
            let name = list.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            files.extend(name.to_string().map(PathBuf::from));
            CoTaskMemFree(Some(name.0 as *const _));
        }
        Ok::<_, Error>(files)
    };
    ask().unwrap_or_default()
}

/// Downloads a file into a folder, which is made when it is missing.
pub fn bring(from: &str, to: &Path) -> bool {
    let _ = to.parent().map(fs::create_dir_all);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        URLDownloadToFileW(None, &HSTRING::from(from), &HSTRING::from(to), 0, None).is_ok()
    }
}

pub fn decode(bytes: &[u8]) -> Option<Recording> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_LITE).ok()?;
        let recording = decode_media(bytes);
        let _ = MFShutdown();
        recording.ok()
    }
}

unsafe fn decode_media(bytes: &[u8]) -> Result<Recording> {
    unsafe {
        let stream = MFCreateMFByteStreamOnStream(SHCreateMemStream(Some(bytes)).as_ref())?;
        let reader = MFCreateSourceReaderFromByteStream(&stream, None)?;
        let audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        let format = MFCreateMediaType()?;
        format.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        format.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        format.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        reader.SetCurrentMediaType(audio, None, &format)?;
        let format = reader.GetCurrentMediaType(audio)?;
        let (channels, rate) = (format.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? as usize, format.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?);
        let mut samples = Vec::new();
        while samples.len() < rate as usize * channels * LONGEST {
            let (mut flags, mut sample) = (0, None);
            reader.ReadSample(audio, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut data, mut length) = (ptr::null_mut(), 0);
                buffer.Lock(&mut data, None, Some(&mut length))?;
                let part = slice::from_raw_parts(data, length as usize);
                samples.extend(part.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]])));
                buffer.Unlock()?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        Ok(Recording { samples, channels, rate })
    }
}
