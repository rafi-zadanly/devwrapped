//! A minimal MP4 writer for one H.264 track and an optional AAC track, with
//! the index (`moov`) before the data so players and upload forms can start
//! before the end of the file.

use crate::RenderError;
use crate::aac::{AacTrack, FRAME_SAMPLES};

/// `stream` is the encoder's Annex B output; `durations` holds one entry per frame.
pub(crate) fn mux(
    width: u16,
    height: u16,
    timescale: u32,
    stream: &[u8],
    durations: &[u32],
    audio: Option<&AacTrack>,
) -> Result<Vec<u8>, RenderError> {
    let missing = || RenderError::Video("the encoder wrote no SPS/PPS".into());
    let mut sps = None;
    let mut pps = None;
    let mut samples: Vec<Vec<u8>> = Vec::with_capacity(durations.len());
    let mut sync = Vec::new();
    let mut pending = Vec::new();
    for nal in nals(stream) {
        let kind = nal[0] & 0x1f;
        match kind {
            7 => sps = sps.or_else(|| Some(with_bt709(nal))),
            8 => pps = pps.or_else(|| Some(nal.to_vec())),
            _ => {
                pending.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                pending.extend_from_slice(nal);
                // first_mb_in_slice is ue(v); 0 codes as a single 1 bit, and marks a new frame.
                let new_frame = matches!(kind, 1 | 5) && nal.get(1).is_some_and(|b| b & 0x80 != 0);
                if new_frame {
                    if kind == 5 {
                        sync.push(samples.len() as u32 + 1);
                    }
                    samples.push(std::mem::take(&mut pending));
                } else if matches!(kind, 1 | 5)
                    && let Some(last) = samples.last_mut()
                {
                    last.append(&mut pending);
                }
            }
        }
    }
    if samples.len() != durations.len() {
        return Err(RenderError::Video(format!("encoded {} frames for {} steps", samples.len(), durations.len())));
    }
    let (sps, pps) = (sps.ok_or_else(missing)?, pps.ok_or_else(missing)?);
    if sps.len() < 4 {
        return Err(missing());
    }

    let mut tracks = vec![Track {
        timescale,
        media: Media::Video { width, height, sps: &sps, pps: &pps, sync: &sync },
        samples: &samples,
        durations: durations.to_vec(),
    }];
    if let Some(audio) = audio {
        tracks.push(Track {
            timescale: audio.sample_rate,
            media: Media::Audio { config: audio.config },
            samples: &audio.frames,
            durations: vec![FRAME_SAMPLES; audio.frames.len()],
        });
    }

    // The data holds each track's samples as one chunk, one track after the other.
    let ftyp = boxed(b"ftyp", &[b"isom".as_slice(), &512u32.to_be_bytes(), b"isomiso2avc1mp41"].concat());
    // Chunk offsets are fixed-size fields, so the index has the same size either way.
    let probe = moov(&tracks, &vec![0; tracks.len()]);
    let mut offset = (ftyp.len() + probe.len() + 8) as u32;
    let mut offsets = Vec::new();
    for track in &tracks {
        offsets.push(offset);
        offset += track.data_len() as u32;
    }
    let mdat_len: usize = tracks.iter().map(Track::data_len).sum();
    let mut out = ftyp;
    out.extend(moov(&tracks, &offsets));
    out.extend_from_slice(&((mdat_len + 8) as u32).to_be_bytes());
    out.extend_from_slice(b"mdat");
    for track in &tracks {
        track.samples.iter().for_each(|s| out.extend_from_slice(s));
    }
    Ok(out)
}

enum Media<'a> {
    Video {
        width: u16,
        height: u16,
        sps: &'a [u8],
        pps: &'a [u8],
        sync: &'a [u32],
    },
    /// AAC-LC, mono.
    Audio {
        config: [u8; 2],
    },
}

struct Track<'a> {
    timescale: u32,
    media: Media<'a>,
    samples: &'a [Vec<u8>],
    durations: Vec<u32>,
}

const MOVIE_TIMESCALE: u32 = 1000;
const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];

fn moov(tracks: &[Track], offsets: &[u32]) -> Vec<u8> {
    let ms = tracks.iter().map(Track::duration_ms).max().unwrap_or(0);
    let mut mvhd = vec![0u8; 4 + 8];
    mvhd.extend(be(&[MOVIE_TIMESCALE, ms, 0x10000]));
    mvhd.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    mvhd.extend(be(&MATRIX));
    mvhd.extend([0u8; 24]);
    mvhd.extend(be(&[tracks.len() as u32 + 1]));

    let mut body = boxed(b"mvhd", &mvhd);
    for (i, (track, &offset)) in tracks.iter().zip(offsets).enumerate() {
        body.extend(track.trak(i as u32 + 1, offset));
    }
    boxed(b"moov", &body)
}

impl Track<'_> {
    fn data_len(&self) -> usize {
        self.samples.iter().map(Vec::len).sum()
    }

    fn ticks(&self) -> u32 {
        self.durations.iter().sum()
    }

    fn duration_ms(&self) -> u32 {
        (u64::from(self.ticks()) * u64::from(MOVIE_TIMESCALE) / u64::from(self.timescale)) as u32
    }

    fn trak(&self, id: u32, chunk_offset: u32) -> Vec<u8> {
        let (volume, width, height) = match self.media {
            Media::Video { width, height, .. } => (0, width, height),
            Media::Audio { .. } => (0x0100, 0, 0),
        };
        let mut tkhd = vec![0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0];
        tkhd.extend(be(&[id, 0, self.duration_ms(), 0, 0]));
        tkhd.extend([0, 0, 0, 0]);
        tkhd.extend((volume as u16).to_be_bytes());
        tkhd.extend([0, 0]);
        tkhd.extend(be(&MATRIX));
        tkhd.extend(be(&[u32::from(width) << 16, u32::from(height) << 16]));

        let mut mdhd = vec![0u8; 4 + 8];
        mdhd.extend(be(&[self.timescale, self.ticks()]));
        mdhd.extend([0x55, 0xC4, 0, 0]);

        let (handler, name, header) = match self.media {
            Media::Video { .. } => (b"vide", "VideoHandler", boxed(b"vmhd", &[0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0])),
            Media::Audio { .. } => (b"soun", "SoundHandler", boxed(b"smhd", &[0, 0, 0, 0, 0, 0, 0, 0])),
        };
        let mut hdlr = vec![0u8; 8];
        hdlr.extend(handler);
        hdlr.extend([0u8; 12]);
        hdlr.extend(name.as_bytes());
        hdlr.push(0);

        let dref = [&[0u8, 0, 0, 0, 0, 0, 0, 1][..], &boxed(b"url ", &[0, 0, 0, 1])].concat();
        let dinf = boxed(b"dinf", &boxed(b"dref", &dref));
        let minf = [header, dinf, boxed(b"stbl", &self.stbl(chunk_offset))].concat();
        let mdia = [boxed(b"mdhd", &mdhd), boxed(b"hdlr", &hdlr), boxed(b"minf", &minf)].concat();
        boxed(b"trak", &[boxed(b"tkhd", &tkhd), boxed(b"mdia", &mdia)].concat())
    }

    /// The sample table: all samples sit in one chunk at `chunk_offset`.
    fn stbl(&self, chunk_offset: u32) -> Vec<u8> {
        let mut stts = vec![0u8; 4];
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for &d in &self.durations {
            match runs.last_mut() {
                Some((n, last)) if *last == d => *n += 1,
                _ => runs.push((1, d)),
            }
        }
        stts.extend(be(&[runs.len() as u32]));
        runs.iter().for_each(|&(n, d)| stts.extend(be(&[n, d])));

        let n = self.samples.len() as u32;
        let mut stsc = vec![0u8; 4];
        stsc.extend(be(&[1, 1, n, 1]));
        let mut stsz = vec![0u8; 4];
        stsz.extend(be(&[0, n]));
        stsz.extend(be(&self.samples.iter().map(|s| s.len() as u32).collect::<Vec<_>>()));
        let mut stco = vec![0u8; 4];
        stco.extend(be(&[1, chunk_offset]));

        let entry = match self.media {
            Media::Video { width, height, sps, pps, .. } => avc1(width, height, sps, pps),
            Media::Audio { config } => mp4a(self.timescale, config),
        };
        let mut stbl =
            [boxed(b"stsd", &[&[0u8, 0, 0, 0, 0, 0, 0, 1][..], &entry].concat()), boxed(b"stts", &stts)].concat();
        // Every audio frame is a sync sample, which an absent `stss` says.
        if let Media::Video { sync, .. } = self.media {
            let mut stss = vec![0u8; 4];
            stss.extend(be(&[sync.len() as u32]));
            stss.extend(be(sync));
            stbl.extend(boxed(b"stss", &stss));
        }
        stbl.extend([boxed(b"stsc", &stsc), boxed(b"stsz", &stsz), boxed(b"stco", &stco)].concat());
        stbl
    }
}

fn avc1(width: u16, height: u16, sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut avcc = vec![1, sps[1], sps[2], sps[3], 0xFF, 0xE1];
    avcc.extend_from_slice(&(sps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(sps);
    avcc.push(1);
    avcc.extend_from_slice(&(pps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(pps);
    let colr = [b"nclx".as_slice(), &[0, 1, 0, 1, 0, 1, 0]].concat();

    let mut entry = vec![0u8, 0, 0, 0, 0, 0, 0, 1];
    entry.extend([0u8; 16]);
    entry.extend(width.to_be_bytes());
    entry.extend(height.to_be_bytes());
    entry.extend(be(&[0x0048_0000, 0x0048_0000, 0]));
    entry.extend([0, 1]);
    entry.extend([0u8; 32]);
    entry.extend([0, 0x18, 0xFF, 0xFF]);
    entry.extend(boxed(b"avcC", &avcc));
    entry.extend(boxed(b"colr", &colr));
    boxed(b"avc1", &entry)
}

/// The AAC sample entry, with its decoder configuration in an `esds` box
/// (ISO/IEC 14496-14 and the descriptors of 14496-1).
fn mp4a(sample_rate: u32, config: [u8; 2]) -> Vec<u8> {
    let descriptor = |tag: u8, body: &[u8]| [&[tag, body.len() as u8][..], body].concat();
    // objectTypeIndication 0x40 (MPEG-4 audio), streamType 5 (audio) with the
    // upstream flag clear and the reserved bit set, then buffer size and bitrates left open.
    let decoder_config = [&[0x40, 0x15, 0, 0, 0][..], &be(&[0, 0]), &descriptor(0x05, &config)].concat();
    let es = [&[0, 0, 0][..], &descriptor(0x04, &decoder_config), &descriptor(0x06, &[0x02])].concat();
    let esds = [&[0u8, 0, 0, 0][..], &descriptor(0x03, &es)].concat();

    let mut entry = vec![0u8, 0, 0, 0, 0, 0, 0, 1];
    entry.extend([0u8; 8]);
    // One channel of 16-bit samples.
    entry.extend([0, 1, 0, 16, 0, 0, 0, 0]);
    entry.extend(be(&[sample_rate << 16]));
    entry.extend(boxed(b"esds", &esds));
    boxed(b"mp4a", &entry)
}

fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(&((body.len() + 8) as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

fn be(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn nals(stream: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= stream.len() {
        if stream[i..i + 3] == [0, 0, 1] {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(k, &start)| {
            let mut end = starts.get(k + 1).map_or(stream.len(), |&next| next - 3);
            while end > start && stream[end - 1] == 0 {
                end -= 1;
            }
            &stream[start..end]
        })
        .filter(|nal| !nal.is_empty())
        .collect()
}

/// The encoder writes no VUI, so players guess the colors (and ffmpeg guesses
/// BT.601). Its SPS ends with `vui_parameters_present_flag = 0`, so set that
/// bit and append a VUI that says BT.709.
fn with_bt709(sps: &[u8]) -> Vec<u8> {
    let raw = unescape(sps);
    let mut bits: Vec<bool> = raw[1..].iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 == 1)).collect();
    while bits.last() == Some(&false) {
        bits.pop();
    }
    bits.pop();
    if bits.last() != Some(&false) {
        return sps.to_vec();
    }
    *bits.last_mut().expect("checked above") = true;
    let mut push = |value: u32, width: u32| bits.extend((0..width).rev().map(|i| value >> i & 1 == 1));
    // Video signal type (format 5, limited range) with BT.709 colour description; nothing else.
    push(0b001_1010, 7);
    push(1, 1);
    push(0x01_01_01, 24);
    push(0, 6);
    bits.push(true);
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }
    let mut out = vec![raw[0]];
    out.extend(bits.chunks(8).map(|byte| byte.iter().fold(0u8, |acc, &b| acc << 1 | u8::from(b))));
    escape(&out)
}

fn unescape(nal: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(nal.len());
    let mut zeros = 0;
    for &b in nal {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}

fn escape(rbsp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rbsp.len() + 4);
    let mut zeros = 0;
    for &b in rbsp {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_codes_split_nal_units() {
        let stream = [0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, 0, 0, 3, 1];
        let units = nals(&stream);
        assert_eq!(units, [&[0x67, 1, 2][..], &[0x68, 3], &[0x65, 0, 0, 3, 1]]);
    }

    #[test]
    fn escaping_round_trips() {
        let rbsp = [0x67, 0, 0, 1, 0, 0, 0, 7, 0, 0];
        assert_eq!(unescape(&escape(&rbsp)), rbsp);
        assert_eq!(escape(&[0, 0, 1]), [0, 0, 3, 1]);
    }

    #[test]
    fn the_vui_flag_is_set() {
        let sps = [0x67, 0b1010_0010, 0b1000_0000];
        let tagged = with_bt709(&sps);
        assert_eq!(tagged[..2], [0x67, 0b1010_0011], "flag set");
        assert_eq!(tagged.len(), 7, "VUI appended");
    }
}
