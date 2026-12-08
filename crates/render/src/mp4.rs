//! A minimal MP4 writer for one H.264 track, with the index (`moov`) before
//! the data so players and upload forms can start before the end of the file.

use crate::RenderError;

/// `stream` is the encoder's Annex B output; `durations` holds one entry per frame.
pub(crate) fn mux(
    width: u16,
    height: u16,
    timescale: u32,
    stream: &[u8],
    durations: &[u32],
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

    let ftyp = boxed(b"ftyp", &[b"isom".as_slice(), &512u32.to_be_bytes(), b"isomiso2avc1mp41"].concat());
    let track = Track { width, height, timescale, sps: &sps, pps: &pps, samples: &samples, durations, sync: &sync };
    // The chunk offset is a fixed-size field, so the index has the same size either way.
    let probe = track.moov(0);
    let data_start = (ftyp.len() + probe.len() + 8) as u32;
    let mdat_len: usize = samples.iter().map(Vec::len).sum();
    let mut out = ftyp;
    out.extend(track.moov(data_start));
    out.extend_from_slice(&((mdat_len + 8) as u32).to_be_bytes());
    out.extend_from_slice(b"mdat");
    for s in &samples {
        out.extend_from_slice(s);
    }
    Ok(out)
}

struct Track<'a> {
    width: u16,
    height: u16,
    timescale: u32,
    sps: &'a [u8],
    pps: &'a [u8],
    samples: &'a [Vec<u8>],
    durations: &'a [u32],
    sync: &'a [u32],
}

const MOVIE_TIMESCALE: u32 = 1000;
const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];

impl Track<'_> {
    fn moov(&self, data_start: u32) -> Vec<u8> {
        let ticks: u32 = self.durations.iter().sum();
        let ms = (u64::from(ticks) * u64::from(MOVIE_TIMESCALE) / u64::from(self.timescale)) as u32;

        let mut mvhd = vec![0u8; 4 + 8];
        mvhd.extend(be(&[MOVIE_TIMESCALE, ms, 0x10000]));
        mvhd.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        mvhd.extend(be(&MATRIX));
        mvhd.extend([0u8; 24]);
        mvhd.extend(be(&[2]));

        let mut tkhd = vec![0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0];
        tkhd.extend(be(&[1, 0, ms, 0, 0]));
        tkhd.extend([0u8; 8]);
        tkhd.extend(be(&MATRIX));
        tkhd.extend(be(&[u32::from(self.width) << 16, u32::from(self.height) << 16]));

        let mut mdhd = vec![0u8; 4 + 8];
        mdhd.extend(be(&[self.timescale, ticks]));
        mdhd.extend([0x55, 0xC4, 0, 0]);

        let mut hdlr = vec![0u8; 8];
        hdlr.extend(b"vide");
        hdlr.extend([0u8; 12]);
        hdlr.extend(b"VideoHandler\0");

        let vmhd = [0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        let dref = [&[0u8, 0, 0, 0, 0, 0, 0, 1][..], &boxed(b"url ", &[0, 0, 0, 1])].concat();
        let dinf = boxed(b"dinf", &boxed(b"dref", &dref));

        let mut stts = vec![0u8; 4];
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for &d in self.durations {
            match runs.last_mut() {
                Some((n, last)) if *last == d => *n += 1,
                _ => runs.push((1, d)),
            }
        }
        stts.extend(be(&[runs.len() as u32]));
        runs.iter().for_each(|&(n, d)| stts.extend(be(&[n, d])));

        let mut stss = vec![0u8; 4];
        stss.extend(be(&[self.sync.len() as u32]));
        stss.extend(be(self.sync));

        let n = self.samples.len() as u32;
        let mut stsc = vec![0u8; 4];
        stsc.extend(be(&[1, 1, n, 1]));
        let mut stsz = vec![0u8; 4];
        stsz.extend(be(&[0, n]));
        stsz.extend(be(&self.samples.iter().map(|s| s.len() as u32).collect::<Vec<_>>()));
        let mut stco = vec![0u8; 4];
        stco.extend(be(&[1, data_start]));

        let stbl = [
            boxed(b"stsd", &[&[0u8, 0, 0, 0, 0, 0, 0, 1][..], &self.avc1()].concat()),
            boxed(b"stts", &stts),
            boxed(b"stss", &stss),
            boxed(b"stsc", &stsc),
            boxed(b"stsz", &stsz),
            boxed(b"stco", &stco),
        ]
        .concat();
        let minf = [boxed(b"vmhd", &vmhd), dinf, boxed(b"stbl", &stbl)].concat();
        let mdia = [boxed(b"mdhd", &mdhd), boxed(b"hdlr", &hdlr), boxed(b"minf", &minf)].concat();
        let trak = [boxed(b"tkhd", &tkhd), boxed(b"mdia", &mdia)].concat();
        boxed(b"moov", &[boxed(b"mvhd", &mvhd), boxed(b"trak", &trak)].concat())
    }

    fn avc1(&self) -> Vec<u8> {
        let mut avcc = vec![1, self.sps[1], self.sps[2], self.sps[3], 0xFF, 0xE1];
        avcc.extend_from_slice(&(self.sps.len() as u16).to_be_bytes());
        avcc.extend_from_slice(self.sps);
        avcc.push(1);
        avcc.extend_from_slice(&(self.pps.len() as u16).to_be_bytes());
        avcc.extend_from_slice(self.pps);
        let colr = [b"nclx".as_slice(), &[0, 1, 0, 1, 0, 1, 0]].concat();

        let mut entry = vec![0u8, 0, 0, 0, 0, 0, 0, 1];
        entry.extend([0u8; 16]);
        entry.extend(self.width.to_be_bytes());
        entry.extend(self.height.to_be_bytes());
        entry.extend(be(&[0x0048_0000, 0x0048_0000, 0]));
        entry.extend([0, 1]);
        entry.extend([0u8; 32]);
        entry.extend([0, 0x18, 0xFF, 0xFF]);
        entry.extend(boxed(b"avcC", &avcc));
        entry.extend(boxed(b"colr", &colr));
        boxed(b"avc1", &entry)
    }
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
