//! The story's soundtrack: a quiet lo-fi bed written from the year's numbers.
//!
//! Soft seventh chords, a sine bass and a bell melody, with a little echo.
//! There are no drums and the level stays low, so it also sits under any
//! song people add in their app. The rules are in `docs/METRICS.md`; the
//! same year always plays the same song.

use gitreel_core::model::{Forecast, Wrapped};
use gitreel_core::period::Span;

/// 32 kHz keeps everything up to 16 kHz, plenty for soft instruments, and
/// encodes a quarter faster than 44.1 kHz.
pub(crate) const SAMPLE_RATE: u32 = 32_000;

const MIN_BPM: f64 = 72.0;
const MAX_BPM: f64 = 92.0;
/// Night share that turns the song to minor, like the Night Shipper archetype.
const MINOR_NIGHT_SHARE: f64 = 0.35;
/// Lowest key (MIDI C3); the peak hour moves it up to eleven semitones.
const LOWEST_ROOT: u8 = 48;
const BEATS_PER_CHORD: usize = 8;
const BEATS_PER_MELODY_NOTE: usize = 2;
/// The melody moves at most this many scale steps from one note to the next.
const MAX_LEAP: u8 = 2;

/// Two octaves of the pentatonic scale, so no melody note fights the chords.
const MAJOR_SCALE: [u8; 8] = [0, 2, 4, 7, 9, 12, 14, 16];
const MINOR_SCALE: [u8; 8] = [0, 3, 5, 7, 10, 12, 15, 17];
/// Seventh chords in semitones above the key: Imaj7, vi7, IVmaj7, V7.
const MAJOR_CHORDS: [[u8; 4]; 4] = [[0, 4, 7, 11], [9, 12, 16, 19], [5, 9, 12, 16], [7, 11, 14, 17]];
/// i7, VImaj7, IIImaj7, VII7.
const MINOR_CHORDS: [[u8; 4]; 4] = [[0, 3, 7, 10], [8, 12, 15, 19], [3, 7, 10, 14], [10, 14, 17, 20]];

/// Loudest sample, about −8 dBFS (near −20 LUFS): quiet enough for an app
/// to mix another song on top.
const PEAK: f32 = 0.4;
const FADE_IN_SECONDS: f32 = 1.5;
const FADE_OUT_SECONDS: f32 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Major,
    Minor,
}

/// The melody note for one week: a scale step, and how hard it is struck.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Note {
    step: u8,
    loudness: f32,
}

/// The song, before it becomes sound.
#[derive(Debug, Clone, PartialEq)]
pub struct Soundtrack {
    bpm: f64,
    mode: Mode,
    /// MIDI note number of the key.
    root: u8,
    /// One entry per week (per day for a month); `None` for a week without commits.
    weeks: Vec<Option<Note>>,
}

impl Soundtrack {
    /// Write the song for a year.
    pub fn compose(w: &Wrapped) -> Self {
        let bpm = (MIN_BPM + 2.0 * w.totals.per_active_day).clamp(MIN_BPM, MAX_BPM).round();
        let stormy = w.mood.as_ref().is_some_and(|m| m.forecast == Forecast::Stormy);
        let mode = if stormy || w.habits.night_share >= MINOR_NIGHT_SHARE { Mode::Minor } else { Mode::Major };
        let root = LOWEST_ROOT + w.habits.peak_hour % 12;
        let days_per_week = if w.period.span == Span::Month { 1 } else { 7 };
        let counts: Vec<u32> = w.calendar.days.chunks(days_per_week).map(|c| c.iter().sum()).collect();
        Self { bpm, mode, root, weeks: melody(&counts) }
    }

    /// Mono 16-bit PCM at [`SAMPLE_RATE`], `seconds` long.
    pub(crate) fn render(&self, seconds: f32) -> Vec<i16> {
        let len = (seconds * SAMPLE_RATE as f32) as usize;
        let beat = ((60.0 / self.bpm) * f64::from(SAMPLE_RATE)) as usize;
        let (scale, chords) = match self.mode {
            Mode::Major => (MAJOR_SCALE, MAJOR_CHORDS),
            Mode::Minor => (MINOR_SCALE, MINOR_CHORDS),
        };
        let mut mix = vec![0f32; len];

        let chord_len = beat * BEATS_PER_CHORD;
        for (i, start) in (0..len).step_by(chord_len).enumerate() {
            let chord = chords[i % chords.len()];
            for interval in chord {
                add(&mut mix, start, &pad(self.root + interval, chord_len));
            }
            add(&mut mix, start, &bass(self.root - 12 + chord[0], chord_len));
        }

        // The melody walks through the year once, whatever the video's length:
        // each note plays the week it lands on.
        let note_len = beat * BEATS_PER_MELODY_NOTE;
        let notes = (len / note_len).max(1);
        let mut ringing = None;
        for n in 0..notes {
            let week = self.weeks.get(n * self.weeks.len() / notes).copied().flatten();
            let pitch = week.map(|note| self.root + 12 + scale[usize::from(note.step)]);
            // A note that repeats the one before is not struck again; it keeps ringing.
            if let (Some(note), Some(midi)) = (week, pitch)
                && pitch != ringing
            {
                add(&mut mix, n * note_len, &bell(midi, note.loudness));
            }
            ringing = pitch;
        }

        let mut song = room(&mix);
        let loudest = song.iter().fold(0f32, |m, s| m.max(s.abs()));
        if loudest > 0.0 {
            song.iter_mut().for_each(|s| *s *= PEAK / loudest);
        }
        fade(&mut song);
        song.iter().map(|&s| (s * f32::from(i16::MAX)) as i16).collect()
    }
}

/// A melody note per week from its commits. The pitch follows a three-week
/// average by rank, so busy stretches sit high, but moves at most
/// [`MAX_LEAP`] steps at a time. Busier weeks are struck harder.
fn melody(counts: &[u32]) -> Vec<Option<Note>> {
    let average = |i: usize| {
        let window = &counts[i.saturating_sub(1)..(i + 2).min(counts.len())];
        window.iter().sum::<u32>() as f32 / window.len() as f32
    };
    let mut ranked: Vec<f32> = (0..counts.len()).filter(|&i| counts[i] > 0).map(average).collect();
    ranked.sort_by(f32::total_cmp);
    let busiest = counts.iter().copied().max().unwrap_or(0).max(1);
    let steps = MAJOR_SCALE.len();

    let mut previous: Option<u8> = None;
    (0..counts.len())
        .map(|i| {
            if counts[i] == 0 {
                return None;
            }
            let quieter = ranked.partition_point(|&v| v < average(i));
            let target = (quieter * steps / ranked.len()) as u8;
            let step = match previous {
                Some(p) => target.clamp(p.saturating_sub(MAX_LEAP), p + MAX_LEAP),
                None => target,
            };
            previous = Some(step);
            Some(Note { step, loudness: 0.6 + 0.4 * counts[i] as f32 / busiest as f32 })
        })
        .collect()
}

fn frequency(midi: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0)
}

fn seconds(samples: usize) -> f32 {
    samples as f32 / SAMPLE_RATE as f32
}

fn sine(freq: f32, t: f32) -> f32 {
    (freq * t * std::f32::consts::TAU).sin()
}

/// One soft chord voice for `hold` samples: two slightly detuned sines that
/// swell in, then fade out over the start of the next chord.
fn pad(midi: u8, hold: usize) -> Vec<f32> {
    const ATTACK: f32 = 1.2;
    const RELEASE: f32 = 1.0;
    let freq = frequency(midi);
    let len = hold + (RELEASE * SAMPLE_RATE as f32) as usize;
    (0..len)
        .map(|i| {
            let t = seconds(i);
            let envelope = (t / ATTACK).min(1.0) * (seconds(len - i) / RELEASE).min(1.0);
            (sine(freq, t) + sine(freq * 1.003, t)) * 0.025 * envelope
        })
        .collect()
}

/// A round sine bass for `hold` samples.
fn bass(midi: u8, hold: usize) -> Vec<f32> {
    let freq = frequency(midi);
    (0..hold)
        .map(|i| {
            let envelope = (seconds(i) / 0.05).min(1.0) * (seconds(hold - i) / 0.5).min(1.0);
            sine(freq, seconds(i)) * 0.09 * envelope
        })
        .collect()
}

/// A bell or electric-piano note: the overtones fade faster than the tone.
fn bell(midi: u8, loudness: f32) -> Vec<f32> {
    let freq = frequency(midi);
    (0..SAMPLE_RATE as usize * 2)
        .map(|i| {
            let t = seconds(i);
            let tone = sine(freq, t) * (-t / 0.9).exp();
            let overtones = (0.3 * sine(2.0 * freq, t) + 0.1 * sine(3.0 * freq, t)) * (-t / 0.25).exp();
            (tone + overtones) * (t / 0.005).min(1.0) * 0.12 * loudness
        })
        .collect()
}

/// A soft room: two echoes that feed back, a little darker on every pass.
fn room(dry: &[f32]) -> Vec<f32> {
    let mut wet = dry.to_vec();
    for (delay_seconds, feedback) in [(0.29, 0.35), (0.43, 0.3)] {
        let delay = (delay_seconds * SAMPLE_RATE as f32) as usize;
        let mut darker = 0f32;
        for i in delay..wet.len() {
            darker += 0.4 * (wet[i - delay] - darker);
            wet[i] += feedback * darker;
        }
    }
    wet
}

fn add(mix: &mut [f32], start: usize, sound: &[f32]) {
    for (out, s) in mix.iter_mut().skip(start).zip(sound) {
        *out += s;
    }
}

fn fade(song: &mut [f32]) {
    let len = song.len();
    for (i, s) in song.iter_mut().enumerate() {
        let gain = (seconds(i) / FADE_IN_SECONDS).min(seconds(len - i) / FADE_OUT_SECONDS).min(1.0);
        *s *= gain;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitreel_core::{Date, demo, metrics};

    fn demo_year() -> Wrapped {
        metrics::compute(&demo::sample_scan(2026), Date::new(2026, 12, 31))
    }

    #[test]
    fn the_numbers_pick_the_key_mode_and_tempo() {
        let mut w = demo_year();
        w.habits.peak_hour = 14;
        w.habits.night_share = 0.1;
        w.totals.per_active_day = 3.0;
        w.mood = None;
        let song = Soundtrack::compose(&w);
        assert_eq!((song.root, song.mode, song.bpm), (50, Mode::Major, 78.0));

        w.habits.night_share = 0.5;
        w.totals.per_active_day = 40.0;
        let song = Soundtrack::compose(&w);
        assert_eq!((song.mode, song.bpm), (Mode::Minor, MAX_BPM));
        assert_eq!(song.weeks.len(), 53, "one entry per week of 2026");
    }

    #[test]
    fn the_melody_rests_on_quiet_weeks_and_never_leaps() {
        let weeks = melody(&[1, 0, 40, 1, 1, 30, 2, 0, 0, 25]);
        assert_eq!(weeks[1], None);
        assert_eq!(weeks[7], None);
        let steps: Vec<u8> = weeks.iter().flatten().map(|n| n.step).collect();
        assert!(steps.windows(2).all(|p| p[0].abs_diff(p[1]) <= MAX_LEAP), "{steps:?}");
        assert!(weeks.iter().flatten().all(|n| (0.6..=1.0).contains(&n.loudness)));
        assert_eq!(melody(&[0, 0]), [None, None]);
    }

    #[test]
    fn renders_a_soft_song_of_the_requested_length() {
        let song = Soundtrack::compose(&demo_year());
        let pcm = song.render(6.0);
        assert_eq!(pcm.len(), 6 * SAMPLE_RATE as usize);
        assert_eq!(pcm.first(), Some(&0), "fades in from silence");
        let loudest = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        assert!((10_000..=13_108).contains(&loudest), "peaks near −8 dBFS: {loudest}");
        assert_eq!(song.render(6.0), pcm, "the same year sounds the same");
    }
}
