//! The story as an MP4: each slide holds, then crossfades into the next.
//!
//! Encoded in-process with pure-Rust H.264 and AAC encoders, so no ffmpeg is needed.

use rusty_h264_common::YuvFrame;
use rusty_h264_encoder::{Encoder, EncoderConfig, Preset};

use crate::music::{SAMPLE_RATE, Soundtrack};
use crate::{RenderError, SLIDE_SIZE, aac, mp4, rasterize};

pub(crate) const TIMESCALE: u32 = 30;
/// A held slide is repeated every half second instead of every tick, which
/// keeps the encode fast; players show the last frame until the next one.
const HOLD_TICKS: u32 = 15;
const HOLD_REPEATS: u32 = 5;
const LAST_HOLD_REPEATS: u32 = 6;
const FADE_FRAMES: u32 = 12;
/// Constant quality; low enough that small type stays crisp.
const QP: u8 = 20;

/// What to show at each step: a slide, or a blend `t / 256` of the way to the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    pub slide: usize,
    pub blend: u32,
    pub ticks: u32,
}

pub(crate) fn plan(slides: usize) -> Vec<Step> {
    let mut steps = Vec::new();
    for slide in 0..slides {
        let last = slide + 1 == slides;
        let repeats = if last { LAST_HOLD_REPEATS } else { HOLD_REPEATS };
        steps.extend((0..repeats).map(|_| Step { slide, blend: 0, ticks: HOLD_TICKS }));
        if !last {
            steps.extend((1..=FADE_FRAMES).map(|i| Step { slide, blend: i * 256 / (FADE_FRAMES + 1), ticks: 1 }));
        }
    }
    steps
}

/// The story as an MP4, with `music` as its sound track when given.
pub fn story_mp4(slides: &[String], music: Option<&Soundtrack>) -> Result<Vec<u8>, RenderError> {
    let steps = plan(slides.len());
    let seconds = steps.iter().map(|s| s.ticks).sum::<u32>() as f32 / TIMESCALE as f32;
    // The audio encodes on its own thread while the video encodes here.
    let (video, audio) = std::thread::scope(|scope| {
        let audio = music.map(|song| scope.spawn(move || aac::encode(&song.render(seconds), SAMPLE_RATE)));
        let video = encode_video(slides, &steps);
        // A panic on the audio thread carries on here, as if it happened on this one.
        (video, audio.map(|handle| handle.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))))
    });
    let (stream, durations) = video?;
    let audio = audio.transpose()?;
    mp4::mux(SLIDE_SIZE.0 as u16, SLIDE_SIZE.1 as u16, TIMESCALE, &stream, &durations, audio.as_ref())
}

/// The H.264 stream and each frame's duration in ticks.
fn encode_video(slides: &[String], steps: &[Step]) -> Result<(Vec<u8>, Vec<u32>), RenderError> {
    let (width, height) = (SLIDE_SIZE.0 as usize, SLIDE_SIZE.1 as usize);
    let frames: Vec<YuvFrame> = slides
        .iter()
        .map(|svg| Ok(yuv(width, height, rasterize(svg, 1.0)?.data())))
        .collect::<Result<_, RenderError>>()?;

    let mut config = EncoderConfig::new(width, height);
    config.preset = Preset::Fast;
    config.bitrate = 0;
    config.qp = QP;
    config.framerate = TIMESCALE as f32;
    let mut encoder = Encoder::new(config).map_err(|e| RenderError::Video(format!("{e:?}")))?;

    let mut stream = Vec::new();
    let mut durations = Vec::new();
    for step in steps {
        let frame = match step.blend {
            0 => &frames[step.slide],
            t => &blend(&frames[step.slide], &frames[step.slide + 1], t),
        };
        stream.extend(encoder.encode(frame));
        durations.push(step.ticks);
    }
    stream.extend(encoder.flush());
    Ok((stream, durations))
}

/// RGBA (opaque, so premultiplied equals straight) to BT.709 limited-range I420.
fn yuv(width: usize, height: usize, rgba: &[u8]) -> YuvFrame {
    let px = |i: usize| (i32::from(rgba[i * 4]), i32::from(rgba[i * 4 + 1]), i32::from(rgba[i * 4 + 2]));
    let y = (0..width * height)
        .map(|i| {
            let (r, g, b) = px(i);
            (16 + ((47 * r + 157 * g + 16 * b + 128) >> 8)) as u8
        })
        .collect();
    let (cw, ch) = (width / 2, height / 2);
    let mut u = Vec::with_capacity(cw * ch);
    let mut v = Vec::with_capacity(cw * ch);
    for row in 0..ch {
        for col in 0..cw {
            let (mut r, mut g, mut b) = (0, 0, 0);
            for i in [0, 1, width, width + 1].map(|d| 2 * row * width + 2 * col + d) {
                let p = px(i);
                (r, g, b) = (r + p.0, g + p.1, b + p.2);
            }
            u.push((128 + ((-26 * r - 86 * g + 112 * b + 512) >> 10)) as u8);
            v.push((128 + ((112 * r - 102 * g - 10 * b + 512) >> 10)) as u8);
        }
    }
    YuvFrame { width, height, y, u, v }
}

/// YUV is a linear map of RGB, so blending the planes blends the colors.
fn blend(a: &YuvFrame, b: &YuvFrame, t: u32) -> YuvFrame {
    let mix = |x: &[u8], y: &[u8]| -> Vec<u8> {
        x.iter().zip(y).map(|(&p, &q)| ((u32::from(p) * (256 - t) + u32::from(q) * t + 128) >> 8) as u8).collect()
    };
    YuvFrame { width: a.width, height: a.height, y: mix(&a.y, &b.y), u: mix(&a.u, &b.u), v: mix(&a.v, &b.v) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_hold_then_fade() {
        let steps = plan(2);
        let seconds = steps.iter().map(|s| s.ticks).sum::<u32>() as f32 / TIMESCALE as f32;
        assert!((seconds - 5.9).abs() < 0.01, "{seconds}");
        assert!(steps.iter().all(|s| s.blend < 256));
        assert_eq!(steps.last().map(|s| (s.slide, s.blend)), Some((1, 0)));
        assert_eq!(plan(1).len(), LAST_HOLD_REPEATS as usize);
    }

    #[test]
    fn colors_convert_to_bt709() {
        let frame = yuv(2, 2, &[255, 255, 255, 255].repeat(4));
        assert_eq!((frame.y[0], frame.u[0], frame.v[0]), (235, 128, 128));
        let frame = yuv(2, 2, &[0, 0, 0, 255].repeat(4));
        assert_eq!((frame.y[0], frame.u[0], frame.v[0]), (16, 128, 128));
    }
}
