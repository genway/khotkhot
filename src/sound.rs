//! Mixes notes into true stereo and plays them on the default output device.

use crate::pack::Clip;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};

#[cfg_attr(windows, path = "sound/windows.rs")]
#[cfg_attr(unix, path = "sound/unix.rs")]
mod output;

/// An open stream stops computers from sleeping, so pause it after a quiet spell.
const IDLE_SECONDS: u32 = 15;
/// Sounds of more seconds than this make way for each other. Fast typing would pile them up.
const LONG: f32 = 0.45;

pub struct Note {
    pub clip: Arc<Clip>,
    pub gain: f32,
    /// -1 is left and 1 is right.
    pub pan: f32,
    pub pitch: f32,
}

/// Settings that the audio thread reads while playing.
#[derive(Default)]
pub struct Controls {
    /// Percent.
    pub volume: AtomicU32,
    pub stereo: AtomicBool,
    pub room: AtomicBool,
}

pub struct Player {
    pub controls: Arc<Controls>,
    notes: Sender<Note>,
    bell: output::Bell,
}

impl Player {
    pub fn start() -> std::io::Result<Player> {
        let (notes, queue) = channel();
        let controls = Arc::new(Controls::default());
        let bell = output::Bell::new()?;
        let (shared, heard) = (controls.clone(), bell.clone());
        std::thread::spawn(move || output::run(queue, shared, heard));
        Ok(Player { controls, notes, bell })
    }

    pub fn play(&self, note: Note) {
        let _ = self.notes.send(note);
        self.bell.ring();
    }
}

struct Voice {
    note: Note,
    position: f64,
    step: f64,
    left: f32,
    right: f32,
    /// What each frame keeps of the loudness.
    keep: f32,
}

/// A delay line read at fixed distances.
struct Delay {
    buffer: Vec<f32>,
    at: usize,
}

impl Delay {
    fn new(length: usize) -> Delay {
        Delay { buffer: vec![0.0; length.max(1)], at: 0 }
    }

    /// The oldest sample, about to be overwritten.
    fn last(&self) -> f32 {
        self.buffer[self.at]
    }

    /// Adds fading reflections that leave every frequency as loud as it was, so no sound leans to one side.
    fn reflect(&mut self, value: f32) -> f32 {
        let old = self.last();
        let new = value - DIRECT * old;
        self.push(new);
        DIRECT * new + old
    }

    fn push(&mut self, value: f32) {
        self.buffer[self.at] = value;
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
    }
}

/// Milliseconds between the early reflections at the left and right ear. They differ, as beside a real desk, and are
/// too close together to be heard as an echo.
const EARLY: [f32; 2] = [1.1, 1.7];
/// How much of a sound arrives without reflections.
const DIRECT: f32 = 0.75;
const ROOM_LINES: [f32; 4] = [17.3, 21.7, 26.9, 31.3];
const ROOM: f32 = 0.15;

pub struct Mixer {
    rate: f32,
    voices: Vec<Voice>,
    early: [Delay; 2],
    lines: [Delay; 4],
    damped: [f32; 4],
    /// Frames until the reflections have died away.
    tail: usize,
    volume: Option<f32>,
}

impl Mixer {
    pub fn new(rate: u32) -> Mixer {
        let rate = rate as f32;
        let frames = |ms: f32| (ms * rate / 1000.0) as usize;
        Mixer {
            rate,
            voices: Vec::with_capacity(64),
            early: EARLY.map(|ms| Delay::new(frames(ms))),
            lines: ROOM_LINES.map(|ms| Delay::new(frames(ms))),
            damped: [0.0; 4],
            tail: 0,
            volume: None,
        }
    }

    pub fn add(&mut self, note: Note) {
        let is_long = |note: &Note| note.clip.samples.len() as f32 > LONG * note.clip.rate as f32;
        if is_long(&note) {
            // Gone after 40 ms.
            self.voices.iter_mut().filter(|voice| is_long(&voice.note)).for_each(|voice| voice.keep = 1.0 - 170.0 / self.rate);
        }
        let angle = (note.pan + 1.0) * std::f32::consts::FRAC_PI_4;
        self.voices.push(Voice {
            position: 0.0,
            step: note.clip.rate as f64 / self.rate as f64 * note.pitch as f64,
            left: angle.cos() * note.gain,
            right: angle.sin() * note.gain,
            keep: 1.0,
            note,
        });
        self.tail = (self.rate * 0.6) as usize;
    }

    /// Writes one stereo pair per frame. Returns false when everything is silent.
    pub fn render(&mut self, controls: &Controls, output: &mut [[f32; 2]]) -> bool {
        output.fill([0.0; 2]);
        if self.voices.is_empty() && self.tail == 0 {
            return false;
        }
        for voice in &mut self.voices {
            voice.add(output);
        }
        self.voices.retain(|voice| voice.position < voice.note.clip.samples.len() as f64 && voice.left + voice.right > 1e-3);
        if self.voices.is_empty() {
            self.tail = self.tail.saturating_sub(output.len());
        }

        let stereo = controls.stereo.load(Relaxed);
        let room = if controls.room.load(Relaxed) { ROOM } else { 0.0 };
        let target = controls.volume.load(Relaxed) as f32 / 100.0;
        // Glide between volumes so that dragging the slider does not crackle.
        let mut volume = self.volume.unwrap_or(target);
        let glide = (target - volume) / output.len() as f32;
        self.volume = Some(target);
        for frame in output {
            let [mut left, mut right] = *frame;
            // Each side has its own reflections, so a key stays where it is.
            let source = *frame;
            let wide = [self.early[0].reflect(left), self.early[1].reflect(right)];
            if stereo {
                [left, right] = wide;
            }

            // A small feedback network gives the soft decay of a room.
            let out = [0, 1, 2, 3].map(|i| self.lines[i].last());
            let half = out.iter().sum::<f32>() * 0.5;
            for i in 0..4 {
                self.damped[i] += 0.45 * ((out[i] - half) * 0.72 - self.damped[i]);
                self.lines[i].push(self.damped[i] + source[i % 2] * std::f32::consts::FRAC_1_SQRT_2);
            }
            left += room * (out[0] - out[2]);
            right += room * (out[1] - out[3]);

            if !stereo {
                left = (left + right) * 0.5;
                right = left;
            }
            volume += glide;
            *frame = [limit(left * volume), limit(right * volume)];
        }
        true
    }
}

impl Voice {
    fn add(&mut self, output: &mut [[f32; 2]]) {
        let samples = &self.note.clip.samples;
        let at = |i: isize| samples.get(i as usize).map_or(0.0, |x| *x as f32 / 32768.0);
        for frame in output {
            if self.position >= samples.len() as f64 {
                return;
            }
            // Cubic interpolation keeps the highs that a straight line would dull.
            let i = self.position as isize;
            let t = (self.position - i as f64) as f32;
            let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
            let value = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
            frame[0] += value * self.left;
            frame[1] += value * self.right;
            self.position += self.step;
            self.left *= self.keep;
            self.right *= self.keep;
        }
    }
}

/// Identity up to 0.9, then a soft knee that never passes full scale.
fn limit(x: f32) -> f32 {
    let magnitude = x.abs();
    if magnitude <= 0.9 { x } else { x.signum() * (0.9 + 0.1 * ((magnitude - 0.9) * 10.0).tanh()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::Pack;

    fn play(stereo: bool, room: bool, pan: f32, volume: u32) -> Vec<[f32; 2]> {
        play_from("gateron-ink-black", stereo, room, pan, volume)
    }

    fn play_from(id: &str, stereo: bool, room: bool, pan: f32, volume: u32) -> Vec<[f32; 2]> {
        let controls = Controls { volume: volume.into(), stereo: stereo.into(), room: room.into() };
        let clip = Pack::load(id).find(None).down[0].clone();
        let mut mixer = Mixer::new(48000);
        let mut output = vec![[0.0; 2]; 48000];
        assert!(!mixer.render(&controls, &mut output), "silent at rest");
        mixer.add(Note { clip, gain: 1.0, pan, pitch: 1.0 });
        assert!(mixer.render(&controls, &mut output));
        let mut rest = output.clone();
        while mixer.render(&controls, &mut rest) {}
        output
    }

    fn energy(output: &[[f32; 2]], side: usize) -> f32 {
        output.iter().map(|frame| frame[side] * frame[side]).sum()
    }

    #[test]
    fn stereo_is_wide_but_balanced() {
        for room in [false, true] {
            let output = play(true, room, 0.0, 100);
            let (left, right) = (energy(&output, 0), energy(&output, 1));
            let shared: f32 = output.iter().map(|frame| frame[0] * frame[1]).sum();
            let correlation = shared / (left * right).sqrt();
            println!("room {room}: correlation {correlation:.2}, balance {:.2}", left / right);
            assert!((0.2..0.9).contains(&correlation) && (0.8..1.25).contains(&(left / right)));
        }
        assert!(play(false, true, 0.0, 100).iter().all(|frame| frame[0] == frame[1]), "mono is centered");
    }

    #[test]
    fn sounds_stay_where_their_key_is() {
        // The loudness of the sides gives the position back, as measured on the website. Deep sounds used to lean left, and ringing ones right.
        let side = |output: &[[f32; 2]]| energy(output, 1).sqrt().atan2(energy(output, 0).sqrt()) / std::f32::consts::FRAC_PI_4 - 1.0;
        for id in ["cherry-mx-black-abs", "rainy-75", "thock-heavy", "lean-resonant-drum"] {
            for pan in [-0.6, -0.54, -0.12, 0.0, 0.3, 0.6] {
                let (dry, room) = (side(&play_from(id, true, false, pan, 50)), side(&play_from(id, true, true, pan, 50)));
                assert!((dry - pan).abs() < 0.01 && (room - pan).abs() < 0.12, "{id} at {pan}: {dry}, with room sound {room}");
            }
        }
    }

    #[test]
    fn loud_peaks_are_limited_and_the_room_decays() {
        assert!(play(true, true, 0.0, 2000).iter().flatten().all(|x| x.abs() <= 1.0));
        let output = play(true, true, 0.0, 100);
        assert!(energy(&output[36000..], 0) < energy(&output, 0) * 1e-4);
    }

    #[test]
    fn the_room_does_not_echo() {
        let controls = Controls { volume: 50.into(), stereo: true.into(), room: true.into() };
        let mut samples = vec![0; 480];
        samples[0] = 16000;
        let (mut mixer, mut output) = (Mixer::new(48000), vec![[0.0; 2]; 48000]);
        mixer.add(Note { clip: Arc::new(Clip { samples, rate: 48000 }), gain: 1.0, pan: 0.0, pitch: 1.0 });
        mixer.render(&controls, &mut output);
        // What follows a click after 15 ms. It was 12% when it was too much.
        let late = energy(&output[720..], 0) / energy(&output, 0);
        assert!((0.005..0.04).contains(&late), "{late}");
    }

    #[test]
    fn long_sounds_make_way_for_each_other() {
        let controls = Controls { volume: 100.into(), ..Default::default() };
        let mut mixer = Mixer::new(48000);
        for (seconds, left) in [(1, 1), (0, 6)] {
            let samples = vec![1000; 48000 * seconds + 9600];
            let clip = Arc::new(Clip { samples, rate: 48000 });
            for _ in 0..6 {
                mixer.add(Note { clip: clip.clone(), gain: 1.0, pan: 0.0, pitch: 1.0 });
            }
            mixer.render(&controls, &mut vec![[0.0; 2]; 2400]);
            assert_eq!(mixer.voices.len(), left);
            mixer.voices.clear();
        }
    }
}
