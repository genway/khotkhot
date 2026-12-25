//! Plays sound through PulseAudio, which PipeWire also speaks, or else through ALSA. Both are looked up when the app runs.

use std::ffi::{CStr, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::mem::transmute;
use std::ptr::null;

pub const RATE: u32 = 48_000;
/// Frames in one write. This, a few times, is how late a key sounds.
pub const FRAMES: usize = 240;

#[repr(C)]
struct Sample {
    format: c_int,
    rate: u32,
    channels: u8,
}

/// Bytes: the most that waits, what should wait, and what must be there before it starts.
#[repr(C)]
struct Waiting {
    most: u32,
    target: u32,
    first: u32,
    least: u32,
    record: u32,
}

type PulseNew = unsafe extern "C" fn(
    *const c_char, *const c_char, c_int, *const c_char, *const c_char, *const Sample, *const c_void, *const Waiting, *mut c_int,
) -> *mut c_void;
type Write = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void);
type AlsaOpen = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
type AlsaSet = unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
type AlsaWrite = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
type AlsaRecover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
type AlsaClose = unsafe extern "C" fn(*mut c_void) -> c_int;

pub enum Speaker {
    Pulse(*mut c_void, Write, Free),
    Alsa(*mut c_void, AlsaWrite, AlsaRecover, AlsaClose),
}

unsafe fn library(name: &CStr) -> Option<*mut c_void> {
    let library = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW) };
    (!library.is_null()).then_some(library)
}

unsafe fn find(library: *mut c_void, name: &CStr) -> Option<*mut c_void> {
    let found = unsafe { libc::dlsym(library, name.as_ptr()) };
    (!found.is_null()).then_some(found)
}

impl Speaker {
    pub fn open() -> Option<Speaker> {
        unsafe { Speaker::pulse().or_else(|| Speaker::alsa()) }
    }

    unsafe fn pulse() -> Option<Speaker> {
        unsafe {
            let library = library(c"libpulse-simple.so.0")?;
            let new: PulseNew = transmute(find(library, c"pa_simple_new")?);
            let write: Write = transmute(find(library, c"pa_simple_write")?);
            let free: Free = transmute(find(library, c"pa_simple_free")?);
            // 5 stands for 32-bit numbers between -1 and 1.
            let sample = Sample { format: 5, rate: RATE, channels: 2 };
            let bytes = |frames: usize| (frames * 8) as u32;
            let waiting = Waiting { most: bytes(FRAMES * 4), target: bytes(FRAMES * 2), first: bytes(FRAMES), least: bytes(FRAMES), record: u32::MAX };
            let (name, about) = (c"KhotKhot".as_ptr(), c"Keyboard sounds".as_ptr());
            let stream = new(null(), name, 1, null(), about, &sample, null(), &waiting, std::ptr::null_mut());
            (!stream.is_null()).then_some(Speaker::Pulse(stream, write, free))
        }
    }

    unsafe fn alsa() -> Option<Speaker> {
        unsafe {
            let library = library(c"libasound.so.2")?;
            let open: AlsaOpen = transmute(find(library, c"snd_pcm_open")?);
            let set: AlsaSet = transmute(find(library, c"snd_pcm_set_params")?);
            let write: AlsaWrite = transmute(find(library, c"snd_pcm_writei")?);
            let recover: AlsaRecover = transmute(find(library, c"snd_pcm_recover")?);
            let close: AlsaClose = transmute(find(library, c"snd_pcm_close")?);
            let mut device = std::ptr::null_mut();
            if open(&mut device, c"default".as_ptr(), 0, 0) < 0 {
                return None;
            }
            // 14 is the same format, and 3 takes left and right in turn. The last number is the delay in microseconds.
            if set(device, 14, 3, 2, RATE, 1, 15_000) < 0 {
                close(device);
                return None;
            }
            Some(Speaker::Alsa(device, write, recover, close))
        }
    }

    /// Waits until there is room for all of it. False when the output is gone.
    pub fn write(&mut self, sound: &[[f32; 2]]) -> bool {
        unsafe {
            match self {
                Speaker::Pulse(stream, write, _) => write(*stream, sound.as_ptr().cast(), size_of_val(sound), std::ptr::null_mut()) >= 0,
                Speaker::Alsa(device, write, recover, _) => {
                    let mut left = sound;
                    while !left.is_empty() {
                        match write(*device, left.as_ptr().cast(), left.len() as c_ulong) {
                            done @ 0.. => left = &left[(done as usize).min(left.len())..],
                            error if recover(*device, error as c_int, 1) < 0 => return false,
                            _ => {}
                        }
                    }
                    true
                }
            }
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        unsafe {
            match self {
                Speaker::Pulse(stream, _, free) => free(*stream),
                Speaker::Alsa(device, _, _, close) => _ = close(*device),
            }
        }
    }
}
