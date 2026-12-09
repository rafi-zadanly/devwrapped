//! The story's soundtrack: a short chiptune written from the year's numbers.
//!
//! Every choice follows a rule in `docs/METRICS.md`: the commits per week are
//! the melody, the peak hour sets the key, the mood sets major or minor, and
//! the commits per active day set the tempo. The same year always plays the
//! same song.

use gitreel_core::model::{Forecast, Wrapped};
use gitreel_core::period::Span;

/// 32 kHz keeps everything up to 16 kHz, plenty for a chiptune, and encodes a
/// quarter faster than 44.1 kHz.
pub(crate) const SAMPLE_RATE: u32 = 32_000;

const MIN_BPM: f64 = 84.0;
const MAX_BPM: f64 = 124.0;
/// Night share that turns the song to minor, like the Night Shipper archetype.
const MINOR_NIGHT_SHARE: f64 = 0.35;
/// Lowest root note (MIDI C3); the peak hour moves it up to eleven semitones.
const LOWEST_ROOT: u8 = 48;
const BEATS_PER_BAR: usize = 4;
const FADE_IN_SECONDS: f32 = 0.3;
const FADE_OUT_SECONDS: f32 = 1.5;

/// Two octaves of the pentatonic scale: no two notes clash, whatever the data.
const MAJOR_STEPS: [u8; 8] = [0, 2, 4, 7, 9, 12, 14, 16];
const MINOR_STEPS: [u8; 8] = [0, 3, 5, 7, 10, 12, 15, 17];
/// Bass roots per bar, in semitones: I–V–vi–IV, and i–VI–III–VII in minor.
const MAJOR_BASS: [u8; 4] = [0, 7, 9, 5];
const MINOR_BASS: [u8; 4] = [0, 8, 3, 10];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Major,
    Minor,
}

/// The song, before it becomes sound.
#[derive(Debug, Clone, PartialEq)]
pub struct Soundtrack {
    pub bpm: f64,
    pub mode: Mode,
    /// MIDI note number of the key.
    pub root: u8,
    /// One beat per week (per day for a month): a scale step, or a rest
    /// for a week without commits.
    pub melody: Vec<Option<u8>>,
}

impl Soundtrack {
    /// Write the song for a year.
    pub fn compose(w: &Wrapped) -> Self {
        let bpm = (MIN_BPM + 4.0 * w.totals.per_active_day).clamp(MIN_BPM, MAX_BPM).round();
        let stormy = w.mood.as_ref().is_some_and(|m| m.forecast == Forecast::Stormy);
        let mode = if stormy || w.habits.night_share >= MINOR_NIGHT_SHARE { Mode::Minor } else { Mode::Major };
        let root = LOWEST_ROOT + w.habits.peak_hour % 12;
        let days_per_beat = if w.period.span == Span::Month { 1 } else { 7 };
        let counts: Vec<u32> = w.calendar.days.chunks(days_per_beat).map(|c| c.iter().sum()).collect();
        Self { bpm, mode, root, melody: melody(&counts) }
    }

    /// Mono 16-bit PCM at [`SAMPLE_RATE`], `seconds` long. The melody loops
    /// when the video is longer than the year.
    pub(crate) fn render(&self, seconds: f32) -> Vec<i16> {
        let len = (seconds * SAMPLE_RATE as f32) as usize;
        let mut mix = vec![0f32; len];
        let beat = (60.0 / self.bpm * f64::from(SAMPLE_RATE)) as usize;
        let (steps, bass) = match self.mode {
            Mode::Major => (MAJOR_STEPS, MAJOR_BASS),
            Mode::Minor => (MINOR_STEPS, MINOR_BASS),
        };
        let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
        for (n, start) in (0..len).step_by(beat.max(1)).enumerate() {
            let bar = n / BEATS_PER_BAR;
            let bass_note = self.root - 12 + bass[bar % bass.len()];
            add(&mut mix, start, &tone(Wave::Sine, bass_note, beat, 0.22, 0.6));
            if let Some(step) = self.melody.get(n % self.melody.len().max(1)).copied().flatten() {
                let note = self.root + 12 + steps[usize::from(step)];
                add(&mut mix, start, &tone(Wave::Pulse, note, beat / 2, 0.12, 0.25));
            }
            // Drums come in after the first bar.
            if bar > 0 {
                if n % 2 == 0 {
                    add(&mut mix, start, &kick(beat));
                }
                add(&mut mix, start + beat / 2, &hat(&mut noise));
            }
        }
        fade(&mut mix);
        mix.iter().map(|&s| (s.tanh() * f32::from(i16::MAX)) as i16).collect()
    }
}

/// Map each week's commits to a scale step by rank: the busiest weeks play
/// the highest notes. A week without commits is a rest.
fn melody(counts: &[u32]) -> Vec<Option<u8>> {
    let mut active: Vec<u32> = counts.iter().copied().filter(|&n| n > 0).collect();
    active.sort_unstable();
    let top = MAJOR_STEPS.len() - 1;
    counts
        .iter()
        .map(|&n| {
            (n > 0).then(|| {
                // Share of active weeks that are quieter than this one.
                let below = active.partition_point(|&m| m < n);
                (below * top / active.len().max(1)) as u8
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    /// A 25% pulse, the classic chiptune lead.
    Pulse,
}

/// One plucked note: a quick attack, then an exponential decay over `decay` seconds.
fn tone(wave: Wave, midi: u8, len: usize, volume: f32, decay: f32) -> Vec<f32> {
    let freq = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
    let rate = SAMPLE_RATE as f32;
    // A one-pole low-pass at about 3 kHz takes the harsh edge (and the
    // aliasing) off the pulse.
    let smoothing = 1.0 - (-std::f32::consts::TAU * 3_000.0 / rate).exp();
    let mut smoothed = 0f32;
    (0..len)
        .map(|i| {
            let t = i as f32 / rate;
            let phase = (t * freq).fract();
            let raw = match wave {
                Wave::Sine => (phase * std::f32::consts::TAU).sin(),
                Wave::Pulse => {
                    let square = if phase < 0.25 { 1.0 } else { -1.0 };
                    smoothed += smoothing * (square - smoothed);
                    smoothed
                }
            };
            let attack = (t / 0.005).min(1.0);
            // The last 5 ms ramp down, so no note ends with a click.
            let release = ((len - i) as f32 / rate / 0.005).min(1.0);
            raw * volume * attack * release * (-t / decay).exp()
        })
        .collect()
}

/// A sine that drops from 120 to 50 Hz.
fn kick(beat: usize) -> Vec<f32> {
    let rate = SAMPLE_RATE as f32;
    let mut phase = 0f32;
    (0..beat.min(SAMPLE_RATE as usize / 4))
        .map(|i| {
            let t = i as f32 / rate;
            phase += (50.0 + 70.0 * (-t / 0.03).exp()) / rate;
            (phase * std::f32::consts::TAU).sin() * 0.45 * (-t / 0.12).exp()
        })
        .collect()
}

/// A short burst of noise.
fn hat(noise: &mut Noise) -> Vec<f32> {
    let rate = SAMPLE_RATE as f32;
    (0..SAMPLE_RATE as usize / 25).map(|i| noise.next() * 0.05 * (-(i as f32) / rate / 0.012).exp()).collect()
}

fn add(mix: &mut [f32], start: usize, sound: &[f32]) {
    for (out, s) in mix.iter_mut().skip(start).zip(sound) {
        *out += s;
    }
}

fn fade(mix: &mut [f32]) {
    let rate = SAMPLE_RATE as f32;
    let len = mix.len();
    for (i, s) in mix.iter_mut().enumerate() {
        let from_start = i as f32 / rate / FADE_IN_SECONDS;
        let to_end = (len - i) as f32 / rate / FADE_OUT_SECONDS;
        *s *= from_start.min(to_end).min(1.0);
    }
}

/// Deterministic white noise (xorshift64), so the same year sounds the same.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 23) as f32 - 1.0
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
        assert_eq!((song.root, song.mode, song.bpm), (50, Mode::Major, 96.0));

        w.habits.night_share = 0.5;
        w.totals.per_active_day = 40.0;
        let song = Soundtrack::compose(&w);
        assert_eq!((song.mode, song.bpm), (Mode::Minor, MAX_BPM));
        assert_eq!(song.melody.len(), 53, "one beat per week of 2026");
    }

    #[test]
    fn busier_weeks_play_higher_and_empty_weeks_rest() {
        assert_eq!(melody(&[0, 1, 5, 9, 1]), [None, Some(0), Some(3), Some(5), Some(0)]);
        assert_eq!(melody(&[0, 0]), [None, None]);
    }

    #[test]
    fn renders_the_requested_length_and_is_not_silent() {
        let song = Soundtrack::compose(&demo_year());
        let pcm = song.render(2.0);
        assert_eq!(pcm.len(), 2 * SAMPLE_RATE as usize);
        assert!(pcm.iter().any(|&s| s.unsigned_abs() > 2_000), "audible");
        assert_eq!(pcm.first(), Some(&0), "fades in from silence");
        assert_eq!(song.render(2.0), pcm, "the same year sounds the same");
    }
}
