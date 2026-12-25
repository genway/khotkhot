//! Plays sound with an audio queue, which follows the output that the user chooses, and asks the Mac about its devices.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub const RATE: u32 = 48_000;
/// Frames in one write. This, a few times, is how late a key sounds.
pub const FRAMES: usize = 240;
const BUFFERS: usize = 3;

#[repr(C)]
struct Format {
    rate: f64,
    kind: u32,
    flags: u32,
    packet: u32,
    frames: u32,
    frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *mut c_void,
    size: u32,
}

type Done = extern "C" fn(*mut c_void, *mut c_void, *mut Buffer);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(
        format: *const Format, done: Done, user: *mut c_void, thread: *const c_void, mode: *const c_void, flags: u32, queue: *mut *mut c_void,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: *mut c_void, size: u32, buffer: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(queue: *mut c_void, buffer: *mut Buffer, count: u32, packets: *const c_void) -> i32;
    fn AudioQueueStart(queue: *mut c_void, time: *const c_void) -> i32;
    fn AudioQueueDispose(queue: *mut c_void, now: u8) -> i32;
}

pub struct Speaker {
    queue: *mut c_void,
    /// Buffers that have played.
    free: Receiver<usize>,
    /// Belongs to the callback, until the queue is gone.
    sender: *mut Sender<usize>,
    waiting: usize,
}

extern "C" fn done(user: *mut c_void, _: *mut c_void, buffer: *mut Buffer) {
    let _ = unsafe { &*user.cast::<Sender<usize>>() }.send(buffer as usize);
}

impl Speaker {
    pub fn open() -> Option<Speaker> {
        // Numbers between -1 and 1, one beside the other.
        let kind = u32::from_be_bytes(*b"lpcm");
        let format = Format { rate: RATE as f64, kind, flags: 1 | 8, packet: 8, frames: 1, frame: 8, channels: 2, bits: 32, reserved: 0 };
        let (sender, free) = channel();
        let sender = Box::into_raw(Box::new(sender));
        let mut queue = null_mut();
        unsafe {
            if AudioQueueNewOutput(&format, done, sender.cast(), null(), null(), 0, &mut queue) != 0 {
                drop(Box::from_raw(sender));
                return None;
            }
            let speaker = Speaker { queue, free, sender, waiting: 0 };
            for _ in 0..BUFFERS {
                let mut buffer = null_mut();
                if AudioQueueAllocateBuffer(queue, (FRAMES * 8) as u32, &mut buffer) != 0 {
                    return None;
                }
                let _ = (*sender).send(buffer as usize);
            }
            Some(speaker)
        }
    }

    /// Waits until there is room for all of it. False when the output is gone.
    pub fn write(&mut self, sound: &[[f32; 2]]) -> bool {
        let Ok(buffer) = self.free.recv_timeout(Duration::from_secs(2)) else { return false };
        let buffer = buffer as *mut Buffer;
        unsafe {
            let size = size_of_val(sound).min((*buffer).capacity as usize);
            sound.as_ptr().cast::<u8>().copy_to_nonoverlapping((*buffer).data.cast(), size);
            (*buffer).size = size as u32;
            if AudioQueueEnqueueBuffer(self.queue, buffer, 0, null()) != 0 {
                return false;
            }
            self.waiting += 1;
            // It starts once all buffers have something to play.
            self.waiting != BUFFERS || AudioQueueStart(self.queue, null()) == 0
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        unsafe {
            AudioQueueDispose(self.queue, 1);
            drop(Box::from_raw(self.sender));
        }
    }
}

#[repr(C)]
struct Address {
    what: u32,
    part: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyDataSize(object: u32, address: *const Address, qualifiers: u32, qualifier: *const c_void, size: *mut u32) -> i32;
    fn AudioObjectGetPropertyData(object: u32, address: *const Address, qualifiers: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
}

/// The sound system as a whole.
const SYSTEM: u32 = 1;

/// Numbers that the Mac keeps about a device. Each has a name of four letters.
fn ask(object: u32, what: &[u8; 4], part: &[u8; 4]) -> Option<Vec<u32>> {
    let address = Address { what: u32::from_be_bytes(*what), part: u32::from_be_bytes(*part), element: 0 };
    let mut size = 0;
    unsafe {
        if AudioObjectGetPropertyDataSize(object, &address, 0, null(), &mut size) != 0 {
            return None;
        }
        let mut data = vec![0u32; size as usize / size_of::<u32>()];
        let known = AudioObjectGetPropertyData(object, &address, 0, null(), &mut size, data.as_mut_ptr().cast()) == 0;
        known.then_some(data)
    }
}

pub fn microphone_in_use() -> Option<bool> {
    let microphone = *ask(SYSTEM, b"dIn ", b"glob")?.first()?;
    Some(*ask(microphone, b"gone", b"glob")?.first()? != 0)
}

/// Whether another program plays any sound. Macs know this since version 14.2.
pub fn music_plays() -> Option<bool> {
    let programs = ask(SYSTEM, b"prs#", b"glob")?;
    let first = |program: u32, what| ask(program, what, b"glob").and_then(|list| list.first().copied());
    Some(programs.into_iter().any(|program| first(program, b"piro") == Some(1) && first(program, b"ppid") != Some(std::process::id())))
}

pub fn no_headphones() -> Option<bool> {
    let output = *ask(SYSTEM, b"dOut", b"glob")?.first()?;
    let way = ask(output, b"tran", b"glob")?.first()?.to_be_bytes();
    Some(match &way {
        // The socket of the Mac itself, or its speakers.
        b"bltn" => ask(output, b"ssrc", b"outp").and_then(|source| source.first().copied()) != Some(u32::from_be_bytes(*b"hdpn")),
        b"blue" | b"blea" => false,
        _ => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_takes_its_time() {
        // Some machines have no output.
        let Some(mut speaker) = Speaker::open().filter(|_| ask(SYSTEM, b"dOut", b"glob").is_some_and(|list| list[0] != 0)) else {
            return println!("no output here");
        };
        let start = std::time::Instant::now();
        assert!((0..100).all(|_| speaker.write(&[[0.0; 2]; FRAMES])));
        // Half a second of sound, of which a part still waits to be played.
        let took = start.elapsed().as_millis();
        println!("100 writes took {took} ms");
        assert!((300..2000).contains(&took), "{took}");
        println!("microphone {:?}, music {:?}, no headphones {:?}", microphone_in_use(), music_plays(), no_headphones());
    }
}
