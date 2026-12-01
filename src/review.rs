use puredub_core::{Audio, MAX_READ_FRAMES, Project, parse_time};

pub fn first_track(project: &Project) -> usize {
    project
        .tracks
        .iter()
        .position(|t| t.side == project.side)
        .unwrap_or(0)
}
pub fn window(center: f64, span: f64, duration: f64) -> (f64, f64) {
    let width = span.min(duration).max(0.0);
    let start = (center - width / 2.0).clamp(0.0, (duration - width).max(0.0));
    (start, start + width)
}
pub fn valid_cut(project: &Project, index: usize, start: f64, duration: f64) -> bool {
    let end = parse_time(&project.end)
        .ok()
        .filter(|end| *end > 0.0)
        .unwrap_or(duration)
        .min(duration);
    if !start.is_finite() || start < 0.0 || start >= end {
        return false;
    }
    let side = &project.tracks[index].side;
    let previous = project.tracks[..index]
        .iter()
        .rev()
        .find(|t| &t.side == side)
        .and_then(|t| parse_time(&t.start).ok());
    let next = project.tracks[index + 1..]
        .iter()
        .find(|t| &t.side == side)
        .and_then(|t| parse_time(&t.start).ok());
    previous.is_none_or(|p| start > p) && next.is_none_or(|n| start < n)
}
pub fn peaks(audio: &Audio, first: usize, last: usize) -> Result<Vec<f32>, String> {
    let count = last - first;
    let mut result = vec![0.0_f32; 1000];
    if count == 0 {
        return Ok(result);
    }
    let channels = audio.spec().channels as usize;
    let scale = (1u32 << (audio.spec().bits_per_sample - 1)) as f32;
    for at in (first..last).step_by(MAX_READ_FRAMES) {
        let frames = (last - at).min(MAX_READ_FRAMES);
        let samples = audio.read_frames(at, frames)?;
        for (frame, values) in samples.chunks_exact(channels).enumerate() {
            let bin = ((at - first + frame) * result.len() / count).min(result.len() - 1);
            for value in values {
                result[bin] = result[bin].max((*value as f32 / scale).abs());
            }
        }
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    use puredub_core::Track;
    #[test]
    fn detail_reads_multiple_bounded_chunks_and_preserves_a_transient() {
        let path = std::env::temp_dir().join(format!(
            "puredub-detail-{}-{}.wav",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: 48000,
                bits_per_sample: 24,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for frame in 0..96000 {
            writer
                .write_sample(if frame == 70000 { 8_388_607i32 } else { 0 })
                .unwrap();
            writer.write_sample(0i32).unwrap();
        }
        writer.finalize().unwrap();
        let audio = Audio::load(&path).unwrap();
        let detail = peaks(&audio, 0, 96000).unwrap();
        assert!(detail[70000 * 1000 / 96000] > 0.99);
        assert_eq!(detail.iter().filter(|p| **p > 0.0).count(), 1);
        assert!(peaks(&audio, 0, 48000).unwrap().iter().all(|p| *p == 0.0));
        drop(audio);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn side_selection_window_edges_and_cut_order() {
        let mut p = Project {
            side: "B".into(),
            tracks: vec![
                Track {
                    side: "A".into(),
                    ..Default::default()
                },
                Track {
                    side: "B".into(),
                    start: "0:00.000".into(),
                    ..Default::default()
                },
                Track {
                    side: "B".into(),
                    start: "0:10.000".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(first_track(&p), 1);
        assert_eq!(window(0.0, 8.0, 100.0), (0.0, 8.0));
        assert_eq!(window(100.0, 8.0, 100.0), (92.0, 100.0));
        assert_eq!(window(1.0, 8.0, 2.0), (0.0, 2.0));
        assert!(valid_cut(&p, 2, 9.0, 20.0));
        assert!(!valid_cut(&p, 2, 0.0, 20.0));
        assert!(!valid_cut(&p, 2, 21.0, 20.0));
        p.end = "0:09.000".into();
        assert!(!valid_cut(&p, 2, 9.5, 20.0));
    }
}
