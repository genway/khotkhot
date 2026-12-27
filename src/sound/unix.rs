//! Plays the mixed sound on the default output device.

use super::{Controls, IDLE_SECONDS, Mixer, Note};
use port::os::{FRAMES, RATE, Speaker};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// The thread wakes with the notes themselves.
#[derive(Clone)]
pub struct Bell;

impl Bell {
    pub fn new() -> std::io::Result<Bell> {
        Ok(Bell)
    }

    pub fn ring(&self) {}
}

pub fn run(queue: Receiver<Note>, controls: Arc<Controls>, _: Bell) {
    let mut sound = [[0f32; 2]; FRAMES];
    while let Ok(note) = queue.recv() {
        let Some(mut speaker) = Speaker::open() else {
            // No output device. Drop the notes and let the next key try again.
            while queue.try_recv().is_ok() {}
            continue;
        };
        let mut mixer = Mixer::new(RATE);
        mixer.add(note);
        let mut quiet = 0;
        while quiet < IDLE_SECONDS * RATE {
            while let Ok(note) = queue.try_recv() {
                mixer.add(note);
            }
            quiet = if mixer.render(&controls, &mut sound) { 0 } else { quiet + FRAMES as u32 };
            if !speaker.write(&sound) {
                break;
            }
        }
    }
}
