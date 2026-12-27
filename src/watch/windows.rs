//! Asks Windows about the microphone, music and headphones.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Players,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::core::{GUID, Result};

/// `PKEY_AudioEndpoint_FormFactor`
const FORM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };

/// For the thread that asks.
pub fn prepare() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

pub fn microphone_in_use() -> Option<bool> {
    ask_microphone_in_use().ok()
}

pub fn music_plays() -> Option<bool> {
    ask_music_plays().ok()
}

pub fn no_headphones() -> Option<bool> {
    ask_no_headphones().ok()
}

fn devices() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn ask_microphone_in_use() -> Result<bool> {
    unsafe {
        let microphones = devices()?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..microphones.GetCount()? {
            let manager: IAudioSessionManager2 = microphones.Item(i)?.Activate(CLSCTX_ALL, None)?;
            let users = manager.GetSessionEnumerator()?;
            for i in 0..users.GetCount()? {
                if users.GetSession(i)?.GetState()? == AudioSessionStateActive {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// Asks the players that Windows shows beside its volume. Browsers are among them.
fn ask_music_plays() -> Result<bool> {
    for player in Players::RequestAsync()?.get()?.GetSessions()? {
        if player.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing {
            return Ok(true);
        }
    }
    Ok(false)
}

fn ask_no_headphones() -> Result<bool> {
    let form = unsafe {
        let output = devices()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
        u32::try_from(&output.OpenPropertyStore(STGM_READ)?.GetValue(&FORM)?)?
    };
    Ok(![Headphones.0 as u32, Headset.0 as u32].contains(&form))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_answers_every_question() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // A computer without sound has nothing to ask.
        if unsafe { devices().unwrap().GetDefaultAudioEndpoint(eRender, eConsole) }.is_ok() {
            ask_no_headphones().unwrap();
        }
        ask_microphone_in_use().unwrap();
        ask_music_plays().unwrap();
    }
}
