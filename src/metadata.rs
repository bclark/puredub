//! Desktop-only conversion from provider metadata into editable PureDub tracks.
use puredub_core::Track;
use release_metadata::{MetadataProvider, ReleaseId, SearchQuery, musicbrainz::MusicBrainz};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Cassette,
    Cd,
    Vinyl,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cassette => "Cassette",
            Self::Cd => "CD",
            Self::Vinyl => "Vinyl",
        }
    }
}

#[derive(Clone)]
pub struct Release {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub artist: String,
}

pub struct Medium {
    pub label: String,
    pub tracks: Vec<Track>,
    pub inferred_sides: bool,
}

fn client() -> Result<&'static MusicBrainz, String> {
    static CLIENT: OnceLock<Result<MusicBrainz, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| MusicBrainz::new("PureDub/0.1.0 (https://github.com/bclark/puredub)"))
        .as_ref()
        .map_err(Clone::clone)
}

pub fn search(artist: &str, album: &str, format: Format) -> Result<Vec<Release>, String> {
    Ok(client()?
        .search(&SearchQuery {
            artist: artist.into(),
            title: album.into(),
            format: Some(format.name().into()),
        })?
        .into_iter()
        .map(|r| Release {
            id: r.id.value,
            title: r.title,
            detail: r.detail,
            artist: r.artist,
        })
        .collect())
}

pub fn load(id: &str, format: Format) -> Result<(String, Vec<Medium>), String> {
    let release = client()?.load(&ReleaseId {
        provider: "musicbrainz".into(),
        value: id.into(),
    })?;
    Ok((
        release.date.unwrap_or_default(),
        convert_media(release.media, format),
    ))
}

fn convert_media(media: Vec<release_metadata::Medium>, format: Format) -> Vec<Medium> {
    media
        .into_iter()
        .filter(|m| {
            m.format.as_deref().is_some_and(|name| {
                name == format.name() || (format == Format::Vinyl && name.ends_with(" Vinyl"))
            })
        })
        .map(|m| {
            let inferred_sides = format == Format::Cd
                || m.tracks
                    .iter()
                    .any(|t| !matches!(t.side.as_deref(), Some("A" | "B")));
            Medium {
                label: format!("{} {} {}", format.name(), m.position, m.title)
                    .trim()
                    .into(),
                inferred_sides,
                tracks: m
                    .tracks
                    .into_iter()
                    .map(|t| Track {
                        title: t.title,
                        side: t
                            .side
                            .filter(|_| format != Format::Cd)
                            .filter(|s| s == "A" || s == "B")
                            .unwrap_or_else(|| "?".into()),
                        length_ms: t.length_ms,
                        start: String::new(),
                    })
                    .collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Requires a live MusicBrainz connection"]
    fn live_partial_title_without_artist_finds_cd_editions() {
        let releases = search("", "Bizarre Ride", Format::Cd).unwrap();
        assert!(
            releases
                .iter()
                .any(|r| r.title.to_lowercase().contains("bizarre ride")
                    && r.artist.to_lowercase().contains("pharcyde"))
        );
    }

    #[test]
    fn format_filter_keeps_reference_lengths_without_guessing_cd_sides() {
        let medium = |format: &str| release_metadata::Medium {
            position: 1,
            title: String::new(),
            format: Some(format.into()),
            tracks: vec![
                release_metadata::Track {
                    number: "A1".into(),
                    title: "First".into(),
                    side: Some("A".into()),
                    length_ms: Some(123_456),
                },
                release_metadata::Track {
                    number: "2".into(),
                    title: "Second".into(),
                    side: None,
                    length_ms: None,
                },
            ],
        };
        let mixed = vec![medium("Cassette"), medium("CD"), medium("Vinyl")];
        let cd = convert_media(mixed.clone(), Format::Cd);
        assert_eq!(cd.len(), 1);
        assert_eq!(cd[0].label, "CD 1");
        assert!(cd[0].inferred_sides);
        assert_eq!(cd[0].tracks[0].title, "First");
        assert_eq!(cd[0].tracks[0].length_ms, Some(123_456));
        assert_eq!(cd[0].tracks[1].length_ms, None);
        assert!(
            cd[0]
                .tracks
                .iter()
                .all(|t| t.side == "?" && t.start.is_empty())
        );
        let cassette = convert_media(mixed, Format::Cassette);
        assert_eq!(cassette.len(), 1);
        assert_eq!(cassette[0].tracks[0].side, "A");
        assert_eq!(cassette[0].tracks[1].side, "?");
        let vinyl = convert_media(vec![medium("12\" Vinyl"), medium("CD")], Format::Vinyl);
        assert_eq!(vinyl.len(), 1);
        assert_eq!(vinyl[0].tracks[0].side, "A");
    }
}
