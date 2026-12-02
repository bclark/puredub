use lofty::{
    config::WriteOptions,
    tag::{Accessor, Tag, TagExt, TagType},
};
use mp3lame_encoder::{Bitrate, Builder, FlushGap, InterleavedPcm, MonoPcm, Quality};
use puredub_core::{Audio, Project, regions, safe_name};
use std::{
    fs,
    io::{BufReader, BufWriter, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Flac,
    Mp3,
}
impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Self::Flac => "FLAC",
            Self::Mp3 => "MP3",
        }
    }
}
pub struct Report {
    pub count: usize,
    pub folder: PathBuf,
    pub format: Format,
}

pub fn export(
    project: &Project,
    audio: &Audio,
    parent: &Path,
    format: Format,
    bitrate: u16,
) -> Result<Report, String> {
    let folder = parent.join(format!(
        "{} - {} - Side {}{}",
        safe_name(&project.artist),
        safe_name(&project.album),
        safe_name(&project.side),
        if format == Format::Mp3 { " - MP3" } else { "" }
    ));
    let count = if format == Format::Flac {
        puredub_core::export(project, audio, parent)?
    } else {
        export_mp3(project, audio, &folder, bitrate)?
    };
    Ok(Report {
        count,
        folder,
        format,
    })
}

fn export_mp3(
    project: &Project,
    audio: &Audio,
    folder: &Path,
    bitrate: u16,
) -> Result<usize, String> {
    let spans = regions(project, audio)?;
    if ![32_000, 44_100, 48_000].contains(&audio.spec().sample_rate) {
        return Err("MP3 currently supports 32, 44.1 or 48 kHz source WAVs. Choose FLAC for this recording.".into());
    }
    let rate = match bitrate {
        192 => Bitrate::Kbps192,
        256 => Bitrate::Kbps256,
        320 => Bitrate::Kbps320,
        _ => return Err("Choose 192, 256 or 320 kbps for MP3.".into()),
    };
    fs::create_dir(folder)
        .map_err(|e| format!("Choose a new output folder; existing exports are protected: {e}"))?;
    let result = (|| {
        for (index, start, end) in &spans {
            let track = &project.tracks[*index];
            let path = folder.join(format!(
                "{:02} - {}.mp3",
                index + 1,
                safe_name(&track.title)
            ));
            let mut builder = Builder::new().ok_or("Could not create MP3 encoder")?;
            builder
                .set_num_channels(audio.spec().channels as u8)
                .map_err(|e| format!("MP3 channels: {e:?}"))?;
            builder
                .set_sample_rate(audio.spec().sample_rate)
                .map_err(|e| format!("MP3 sample rate: {e:?}"))?;
            builder
                .set_output_sample_rate(std::num::NonZeroU32::new(audio.spec().sample_rate))
                .map_err(|e| format!("MP3 output rate: {e:?}"))?;
            builder
                .set_brate(rate)
                .map_err(|e| format!("MP3 bitrate: {e:?}"))?;
            builder
                .set_quality(Quality::Best)
                .map_err(|e| format!("MP3 quality: {e:?}"))?;
            let mut encoder = builder.build().map_err(|e| format!("MP3 encoder: {e:?}"))?;
            let mut file = BufWriter::new(
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(|e| e.to_string())?,
            );
            let mut encoded = Vec::with_capacity(mp3lame_encoder::max_required_buffer_size(8192));
            for first in (*start..*end).step_by(8192) {
                let pcm: Vec<i16> = audio
                    .read_frames(first, (*end - first).min(8192))?
                    .into_iter()
                    .map(|s| (s >> (audio.spec().bits_per_sample - 16)) as i16)
                    .collect();
                encoded.clear();
                if audio.spec().channels == 1 {
                    encoder.encode_to_vec(MonoPcm(&pcm), &mut encoded)
                } else {
                    encoder.encode_to_vec(InterleavedPcm(&pcm), &mut encoded)
                }
                .map_err(|e| format!("MP3 encoding: {e:?}"))?;
                file.write_all(&encoded).map_err(|e| e.to_string())?;
            }
            encoded.clear();
            encoder
                .flush_to_vec::<FlushGap>(&mut encoded)
                .map_err(|e| format!("MP3 finish: {e:?}"))?;
            file.write_all(&encoded).map_err(|e| e.to_string())?;
            file.flush().map_err(|e| e.to_string())?;
            let mut lame_tag = Vec::with_capacity(4096);
            if encoder.lame_tag_encode_to_vec(&mut lame_tag).is_some() {
                file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                file.write_all(&lame_tag).map_err(|e| e.to_string())?;
                file.flush().map_err(|e| e.to_string())?;
            }
            drop(file);
            let mut tag = Tag::new(TagType::Id3v2);
            tag.set_title(track.title.clone());
            tag.set_artist(project.artist.clone());
            tag.set_album(project.album.clone());
            tag.set_track((*index + 1) as u32);
            tag.set_track_total(project.tracks.len() as u32);
            if let Ok(year) = project.year.get(..4).unwrap_or("").parse::<u32>() {
                tag.insert_text(lofty::tag::ItemKey::RecordingDate, year.to_string());
            }
            tag.save_to_path(&path, WriteOptions::default())
                .map_err(|e| e.to_string())?;
            validate_mp3(
                &path,
                audio.spec().sample_rate,
                audio.spec().channels as usize,
                end - start,
            )?;
            audio.read_frames(*end, 0)?;
        }
        fs::write(folder.join("puredub-project.json"), project.to_json()?)
            .map_err(|e| e.to_string())?;
        fs::write(folder.join("output-settings.json"),format!("{{\"format\":\"MP3\",\"bitrate_kbps\":{bitrate},\"validation\":\"decode and duration check; lossy\"}}")).map_err(|e|e.to_string())?;
        Ok(spans.len())
    })();
    result.map_err(|e: String| {
        format!(
            "Export incomplete: {e}. Partial files remain in {}. Source unchanged.",
            folder.display()
        )
    })
}

fn validate_mp3(path: &Path, rate: u32, channels: usize, expected: usize) -> Result<(), String> {
    let mut decoder = minimp3::Decoder::new(BufReader::new(
        fs::File::open(path).map_err(|e| e.to_string())?,
    ));
    let mut frames = 0usize;
    loop {
        match decoder.next_frame() {
            Ok(frame) => {
                if frame.sample_rate != rate as i32 || frame.channels != channels {
                    return Err("MP3 validation: unexpected audio format".into());
                }
                frames += frame.data.len() / channels;
            }
            Err(minimp3::Error::Eof) => break,
            Err(e) => return Err(format!("MP3 validation: {e:?}")),
        }
    }
    // MP3 adds encoder delay and frame padding; this is a structural check,
    // never a sample-for-sample comparison against the lossless source.
    if frames == 0 || frames.abs_diff(expected) > 3456 {
        return Err("MP3 validation: unexpected decoded duration".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mp3_streams_tags_validates_and_refuses_overwrite() {
        use lofty::{file::TaggedFileExt, probe::Probe};
        let root = std::env::temp_dir().join(format!(
            "puredub-mp3-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        for (bits, channels) in [(16, 1), (24, 2)] {
            let source = root.join(format!("source-{bits}.wav"));
            let mut wav = hound::WavWriter::create(
                &source,
                hound::WavSpec {
                    channels,
                    sample_rate: 48000,
                    bits_per_sample: bits,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            for i in 0..48000 * channels as usize {
                wav.write_sample::<i32>(
                    ((i as f64 * 0.05).sin() * ((1u32 << (bits - 2)) as f64)) as i32,
                )
                .unwrap();
            }
            wav.finalize().unwrap();
            let audio = Audio::load(&source).unwrap();
            let p = Project {
                artist: "Test artist".into(),
                album: format!("Test {bits}"),
                source: source.display().to_string(),
                end: "0:01.000".into(),
                tracks: vec![puredub_core::Track {
                    title: "Track one".into(),
                    side: "A".into(),
                    start: "0:00.000".into(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            let report = export(&p, &audio, &root, Format::Mp3, 320).unwrap();
            assert_eq!(report.count, 1);
            let file = report.folder.join("01 - Track one.mp3");
            let tagged = Probe::open(&file).unwrap().read().unwrap();
            assert_eq!(
                tagged.primary_tag().unwrap().title().as_deref(),
                Some("Track one")
            );
            assert!(export(&p, &audio, &root, Format::Mp3, 320).is_err());
            assert!(report.folder.join("puredub-project.json").exists());
        }
        fs::remove_dir_all(root).unwrap();
    }
}
