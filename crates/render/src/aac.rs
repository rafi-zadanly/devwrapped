//! Mono PCM to AAC-LC frames for the MP4 audio track.

use oxideav_aac::encoder::{EncoderConfig, StreamEncoder};

use crate::RenderError;

/// Plenty for one synthesized mono voice; the apps re-encode anyway.
const BITRATE: u32 = 64_000;
/// The AAC-LC audio object type.
const AAC_LC: u16 = 2;
/// Sample rates in ADTS index order (ISO/IEC 14496-3, table 1.18).
const RATES: [u32; 12] =
    [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000];

/// The encoded track: one raw AAC frame per 1024 samples, plus the two-byte
/// `AudioSpecificConfig` the MP4 sample entry needs.
pub(crate) struct AacTrack {
    pub sample_rate: u32,
    pub config: [u8; 2],
    pub frames: Vec<Vec<u8>>,
}

/// Samples per AAC frame.
pub(crate) const FRAME_SAMPLES: u32 = 1024;

pub(crate) fn encode(pcm: &[i16], sample_rate: u32) -> Result<AacTrack, RenderError> {
    let error = |e: oxideav_aac::Error| RenderError::Audio(format!("{e:?}"));
    let index = RATES
        .iter()
        .position(|&r| r == sample_rate)
        .ok_or_else(|| RenderError::Audio(format!("{sample_rate} Hz is not an AAC sample rate")))?
        as u16;
    let mut encoder =
        StreamEncoder::new(EncoderConfig { sample_rate, channels: 1, bitrate: BITRATE }).map_err(error)?;
    let mut frames = Vec::with_capacity(pcm.len() / FRAME_SAMPLES as usize + 2);
    for hop in pcm.chunks(FRAME_SAMPLES as usize) {
        frames.push(raw_frame(&encoder.encode_frame(hop).map_err(error)?)?);
    }
    frames.push(raw_frame(&encoder.finish().map_err(error)?)?);
    // audioObjectType (5 bits), samplingFrequencyIndex (4), channelConfiguration (4), three zero flags.
    let config = (AAC_LC << 11 | index << 7 | 1 << 3).to_be_bytes();
    Ok(AacTrack { sample_rate, config, frames })
}

/// The frame without its ADTS header: MP4 stores raw frames.
fn raw_frame(adts: &[u8]) -> Result<Vec<u8>, RenderError> {
    let bad = || RenderError::Audio("the encoder wrote a frame without an ADTS header".into());
    if adts.len() < 7 || adts[0] != 0xFF || adts[1] & 0xF0 != 0xF0 {
        return Err(bad());
    }
    // `protection_absent` is the last bit of the second byte; with a CRC the header is 9 bytes.
    let header = if adts[1] & 1 == 1 { 7 } else { 9 };
    adts.get(header..).map(<[u8]>::to_vec).ok_or_else(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_mono_aac_lc() {
        let track = encode(&[0; 3000], 32_000).unwrap();
        // Object type 2, rate index 5, one channel.
        assert_eq!(track.config, [0x12, 0x88]);
        // Three hops for 3000 samples, plus the flush.
        assert_eq!(track.frames.len(), 4);
        assert!(track.frames.iter().all(|f| !f.is_empty() && f[0] != 0xFF));
    }

    #[test]
    fn strips_the_adts_header() {
        assert_eq!(raw_frame(&[0xFF, 0xF1, 0, 0, 0, 0, 0, 42]).unwrap(), [42]);
        assert_eq!(raw_frame(&[0xFF, 0xF0, 0, 0, 0, 0, 0, 0, 0, 42]).unwrap(), [42]);
        assert!(raw_frame(&[0, 1, 2]).is_err());
    }

    #[test]
    fn refuses_other_rates() {
        assert!(encode(&[0; 10], 44_000).is_err());
    }
}
