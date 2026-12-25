//! Plays the mixed sound on the default output device of Windows.

use super::{Controls, IDLE_SECONDS, Mixer, Note};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::core::{Result, w};

/// Wakes the thread that plays.
#[derive(Clone)]
pub struct Bell(HANDLE);

// An event works from every thread.
unsafe impl Send for Bell {}

impl Bell {
    pub fn new() -> std::io::Result<Bell> {
        Ok(Bell(unsafe { CreateEventW(None, false, false, None) }?))
    }

    pub fn ring(&self) {
        let _ = unsafe { SetEvent(self.0) };
    }
}

pub fn run(queue: Receiver<Note>, controls: Arc<Controls>, bell: Bell) {
    let wake = bell.0;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut task = 0;
        let _ = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task);
        let mut reopen = false;
        loop {
            if !reopen {
                WaitForSingleObject(wake, INFINITE);
            }
            // Returns normally when another output becomes the default.
            reopen = session(&queue, &controls, wake).is_ok();
            if !reopen {
                // No output device, or it was unplugged. Drop the notes and let the next key try again.
                while queue.try_recv().is_ok() {}
            }
        }
    }
}

unsafe fn default_device(devices: &IMMDeviceEnumerator) -> Result<(IMMDevice, String)> {
    unsafe {
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = device.GetId()?;
        let name = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as _));
        Ok((device, name))
    }
}

struct Stream {
    client: IAudioClient,
    rate: u32,
    channels: usize,
    /// Frames to keep queued.
    depth: u32,
}

/// Opens the shortest period the driver offers, in the device's own format.
unsafe fn open_fast(device: &IMMDevice) -> Result<Stream> {
    unsafe {
        let client: IAudioClient3 = device.Activate(CLSCTX_ALL, None)?;
        let format = client.GetMixFormat()?;
        let result = (|| {
            let basic = format.read_unaligned();
            let float = match basic.wFormatTag as u32 {
                WAVE_FORMAT_IEEE_FLOAT => true,
                WAVE_FORMAT_EXTENSIBLE => {
                    let subtype = (format as *const WAVEFORMATEXTENSIBLE).read_unaligned().SubFormat;
                    subtype == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
                }
                _ => false,
            };
            if !float || basic.wBitsPerSample != 32 {
                return Err(AUDCLNT_E_UNSUPPORTED_FORMAT.into());
            }
            let (mut normal, mut step, mut shortest, mut longest) = (0, 0, 0, 0);
            client.GetSharedModeEnginePeriod(format, &mut normal, &mut step, &mut shortest, &mut longest)?;
            client.InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, shortest, format, None)?;
            let (rate, channels) = (basic.nSamplesPerSec, basic.nChannels as usize);
            Ok(Stream { client: client.clone().into(), rate, channels, depth: shortest * 2 })
        })();
        CoTaskMemFree(Some(format as _));
        result
    }
}

/// Works everywhere, with Windows converting to the device's format.
unsafe fn open_compatible(device: &IMMDevice) -> Result<Stream> {
    unsafe {
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let rate = 48000;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
            nChannels: 2,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let convert = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | convert;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, &format, None)?;
        Ok(Stream { client, rate, channels: 2, depth: u32::MAX })
    }
}

unsafe fn session(queue: &Receiver<Note>, controls: &Controls, wake: HANDLE) -> Result<()> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let (device, id) = default_device(&devices)?;
        let Stream { client, rate, channels, depth } = open_fast(&device).or_else(|_| open_compatible(&device))?;
        let ready = CreateEventW(None, false, false, None)?;
        let result = (|| {
            client.SetEventHandle(ready)?;
            let depth = depth.min(client.GetBufferSize()?);
            let output: IAudioRenderClient = client.GetService()?;
            if let Ok(session) = client.GetService::<IAudioSessionControl>() {
                let _ = session.SetDisplayName(w!("KhotKhot"), std::ptr::null());
            }
            let mut mixer = Mixer::new(rate);
            let mut buffer = vec![[0f32; 2]; depth as usize];
            let mut quiet = 0;
            client.Start()?;
            loop {
                if WaitForSingleObject(ready, 2000) != WAIT_OBJECT_0 {
                    return Err(AUDCLNT_E_DEVICE_INVALIDATED.into());
                }
                let frames = depth.saturating_sub(client.GetCurrentPadding()?);
                if frames == 0 {
                    continue;
                }
                while let Ok(note) = queue.try_recv() {
                    mixer.add(note);
                }
                let playing = mixer.render(controls, &mut buffer[..frames as usize]);
                let target = output.GetBuffer(frames)? as *mut f32;
                let target = std::slice::from_raw_parts_mut(target, frames as usize * channels);
                for (to, from) in target.chunks_exact_mut(channels).zip(&buffer) {
                    to.fill(0.0);
                    if channels == 1 {
                        to[0] = (from[0] + from[1]) * 0.5;
                    } else {
                        to[..2].copy_from_slice(from);
                    }
                }
                output.ReleaseBuffer(frames, 0)?;

                let before = quiet / rate;
                quiet = if playing { 0 } else { quiet + frames };
                if quiet == 0 || quiet / rate == before {
                    continue;
                }
                // Once per quiet second.
                let idle = quiet >= IDLE_SECONDS * rate;
                if idle {
                    client.Stop()?;
                    // The event is still set from notes that already played.
                    let _ = ResetEvent(wake);
                    match queue.try_recv() {
                        Ok(note) => mixer.add(note),
                        Err(_) => _ = WaitForSingleObject(wake, INFINITE),
                    }
                    quiet = 0;
                }
                if default_device(&devices)?.1 != id {
                    return Ok(());
                }
                if idle {
                    client.Start()?;
                }
            }
        })();
        let _ = client.Stop();
        let _ = CloseHandle(ready);
        result
    }
}
