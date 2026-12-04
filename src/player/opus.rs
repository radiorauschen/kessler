//! Opus files — `.opus`, and Opus in an `.ogg` or `.oga`.
//!
//! rodio's decoder knows no Opus, and takes no decoder from outside. So these
//! files are read here: Symphonia's newer Ogg reader takes the stream apart,
//! a pure-Rust Opus decoder (`symphonia-opus`, no C library) turns it into
//! sound, and [`OpusFile`] hands that on as a rodio source like any other —
//! the gapless wrapper, the read-ahead, the tap and the loudness measurement
//! take it as they take the rest.
//!
//! What a decoder of Opus leaves to whoever plays it, this does: the run-up
//! the encoder put in front (`pre-skip`) is dropped, the padding after the
//! last granule too, and a seek starts decoding 80 ms early, as RFC 7845
//! asks, so the decoder has settled where the music is heard again.

use std::fs::File;
use std::io::Read;
use std::num::NonZero;
use std::path::Path;
use std::time::Duration;

use rodio::source::SeekError;
use rodio::Source;
use symphonia_core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia_core::errors::Error as SymphoniaError;
use symphonia_core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia_core::io::MediaSourceStream;
use symphonia_core::units::Timestamp;
use symphonia_format_ogg::OggReader;
use symphonia_opus::OpusDecoder;

/// Opus always decodes at 48 kHz, and its timestamps count at that rate.
const RATE: u32 = 48_000;

/// How far before a seek's target decoding begins: the 80 ms RFC 7845 gives
/// the decoder to converge.
const PRE_ROLL: u64 = 3_840;

/// Whether `path` is Opus: by its extension, or — for `.ogg` and `.oga`, which
/// hold Vorbis as often — by the `OpusHead` at the start of the stream.
pub fn is_opus(path: &Path) -> bool {
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match kind.as_str() {
        "opus" => true,
        "ogg" | "oga" => holds_opus(path),
        _ => false,
    }
}

/// Whether the Ogg file at `path` carries Opus: its first page names the
/// codec in the first bytes of the first packet.
pub fn holds_opus(path: &Path) -> bool {
    let mut head = [0u8; 128];
    let read = File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    head[..read].windows(8).any(|w| w == b"OpusHead")
}

/// An Opus file, decoding as it is played.
pub struct OpusFile {
    reader: OggReader<'static>,
    decoder: OpusDecoder,
    track: u32,
    channels: rodio::ChannelCount,
    /// The encoder's run-up, in frames: what comes before is not music.
    pre_skip: u64,
    /// The timestamp after the last frame of music, when the file says.
    end: Option<u64>,
    /// Nothing before this timestamp is let through: the run-up, or what
    /// was decoded to settle after a seek.
    from: u64,
    /// The samples decoded and not yet handed on, and how far into them.
    held: Vec<f32>,
    at: usize,
    /// The decoder's scratch, interleaved.
    scratch: Vec<f32>,
    done: bool,
}

impl OpusFile {
    /// Open the file at `path`, ready at its start.
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let reader = OggReader::try_new(stream, FormatOptions::default()).map_err(|e| e.to_string())?;
        let track = reader.default_track(TrackType::Audio).ok_or("no opus stream in it")?.clone();
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or("no opus stream in it")?
            .clone();
        let decoder = OpusDecoder::try_new(&params, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
        let count = params.channels.as_ref().map_or(0, |c| c.count());
        let channels = u16::try_from(count).ok().and_then(NonZero::new).ok_or("an opus stream without channels")?;
        let pre_skip = u64::from(track.delay.unwrap_or(0));
        let end = track.num_frames.filter(|&n| n > pre_skip);
        Ok(Self {
            reader,
            decoder,
            track: track.id,
            channels,
            pre_skip,
            end,
            from: pre_skip,
            held: Vec::new(),
            at: 0,
            scratch: Vec::new(),
            done: false,
        })
    }

    /// Decode the next packet into `held`, keeping only what is music and
    /// not before `from`. False once the file is over.
    fn fill(&mut self) -> bool {
        let channels = usize::from(self.channels.get());
        loop {
            if self.done {
                return false;
            }
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) | Err(_) => {
                    self.done = true;
                    return false;
                }
            };
            if packet.track_id != self.track {
                continue;
            }
            let start = packet.pts.get().max(0) as u64;
            if self.end.is_some_and(|end| start >= end) {
                self.done = true;
                return false;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(_) => {
                    self.done = true;
                    return false;
                }
            };
            let frames = decoded.frames();
            self.scratch.clear();
            decoded.copy_to_vec_interleaved(&mut self.scratch);
            let first = self.from.saturating_sub(start).min(frames as u64) as usize;
            let last = self.end.map_or(frames, |end| (end.saturating_sub(start)).min(frames as u64) as usize);
            if first >= last {
                continue;
            }
            self.held.clear();
            self.held.extend_from_slice(&self.scratch[first * channels..last * channels]);
            self.at = 0;
            return true;
        }
    }
}

impl Iterator for OpusFile {
    type Item = rodio::Sample;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.at >= self.held.len() && !self.fill() {
            return None;
        }
        let sample = self.held[self.at];
        self.at += 1;
        Some(sample)
    }
}

impl Source for OpusFile {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(RATE).expect("not zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        self.end.map(|end| Duration::from_secs_f64((end - self.pre_skip) as f64 / f64::from(RATE)))
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let mut target = self.pre_skip + (pos.as_secs_f64() * f64::from(RATE)).round() as u64;
        if let Some(end) = self.end {
            target = target.min(end);
        }
        let ts = i64::try_from(target.saturating_sub(PRE_ROLL)).unwrap_or(i64::MAX);
        self.reader
            .seek(SeekMode::Accurate, SeekTo::Timestamp { ts: Timestamp::new(ts), track_id: self.track })
            .map_err(|e| SeekError::Other(std::sync::Arc::new(std::io::Error::other(e.to_string()))))?;
        self.decoder.reset();
        self.from = target;
        self.held.clear();
        self.at = 0;
        self.done = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::fixtures;

    fn placed(name: &str) -> std::path::PathBuf {
        let path = fixtures::scratch("opus").join(name);
        fixtures::place(&path, fixtures::OPUS);
        path
    }

    #[test]
    fn the_run_up_and_the_padding_are_not_heard() {
        let opus = OpusFile::open(&placed("tenth.opus")).unwrap();
        assert_eq!(opus.total_duration(), Some(Duration::from_millis(100)));
        assert_eq!(opus.count(), 4800);
    }

    #[test]
    fn a_seek_lands_where_asked() {
        let mut opus = OpusFile::open(&placed("seek.opus")).unwrap();
        opus.try_seek(Duration::from_millis(40)).unwrap();
        assert_eq!(opus.count(), 4800 - 1920);
        let mut opus = OpusFile::open(&placed("again.opus")).unwrap();
        let _ = opus.by_ref().take(3000).count();
        opus.try_seek(Duration::ZERO).unwrap();
        assert_eq!(opus.count(), 4800);
    }

    #[test]
    fn opus_in_an_ogg_is_known_by_its_head() {
        assert!(is_opus(&placed("as.ogg")));
        assert!(is_opus(&placed("AS.OPUS")));
        let vorbis = fixtures::scratch("opus-vorbis").join("vorbis.ogg");
        fixtures::place(&vorbis, fixtures::OGG);
        assert!(!is_opus(&vorbis));
    }
}
