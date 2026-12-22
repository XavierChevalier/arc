//! One state of playback for a page, out of what each of its documents reports.

use super::signal::MediaReport;
use solstice_domain::page::MediaState;

#[derive(Debug, Default)]
pub(crate) struct Playback {
    /// Oldest first; one entry for each document that has something to play.
    reports: Vec<Report>,
    last: Summary,
}

#[derive(Debug)]
struct Report {
    document: String,
    media: Option<MediaReport>,
    audible: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Summary {
    pub(crate) media: Option<MediaState>,
    pub(crate) audible: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    Media(Option<MediaState>),
    Audible(bool),
}

impl Playback {
    pub(crate) fn report(&mut self, document: &str, media: Option<MediaReport>, audible: bool) {
        self.reports.retain(|report| report.document != document);
        if media.is_some() || audible {
            self.reports.push(Report {
                document: document.to_owned(),
                media,
                audible,
            });
        }
    }

    /// Forgets the documents that no longer exist.
    pub(crate) fn keep(&mut self, exists: impl Fn(&str) -> bool) {
        self.reports.retain(|report| exists(&report.document));
    }

    /// The document that holds the media the user would point at.
    pub(crate) fn main_document(&self) -> Option<&str> {
        self.main().map(|report| report.document.as_str())
    }

    /// What changed since the last time.
    pub(crate) fn take_changes(&mut self) -> Vec<Change> {
        let summary = Summary {
            media: self
                .main()
                .and_then(|report| report.media.as_ref())
                .map(|media| MediaState {
                    playing: media.playing,
                    title: media.title.clone(),
                    artist: media.artist.clone(),
                    has_video: media.has_video,
                    aspect_ratio: None,
                }),
            audible: self.reports.iter().any(|report| report.audible),
        };
        let media =
            (summary.media != self.last.media).then(|| Change::Media(summary.media.clone()));
        let audible =
            (summary.audible != self.last.audible).then_some(Change::Audible(summary.audible));
        self.last = summary;
        media.into_iter().chain(audible).collect()
    }

    /// What plays comes before what is paused, video before sound, the latest before the others.
    fn main(&self) -> Option<&Report> {
        self.reports
            .iter()
            .filter(|report| report.media.is_some())
            .max_by_key(|report| {
                report
                    .media
                    .as_ref()
                    .map(|media| (media.playing, media.has_video))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media(title: &str, playing: bool, has_video: bool) -> MediaReport {
        MediaReport {
            playing,
            title: title.into(),
            artist: String::new(),
            has_video,
        }
    }

    fn title(playback: &mut Playback) -> Option<String> {
        playback
            .take_changes()
            .into_iter()
            .find_map(|change| match change {
                Change::Media(media) => media.map(|media| media.title),
                Change::Audible(_) => None,
            })
    }

    #[test]
    fn what_plays_wins_over_what_is_paused() {
        let mut playback = Playback::default();
        playback.report("a", Some(media("song", true, false)), true);
        playback.report("b", Some(media("film", false, true)), false);
        assert_eq!(title(&mut playback).as_deref(), Some("song"));
        assert_eq!(playback.main_document(), Some("a"));
    }

    #[test]
    fn nothing_is_announced_twice() {
        let mut playback = Playback::default();
        playback.report("a", Some(media("song", true, false)), true);
        assert_eq!(playback.take_changes().len(), 2);
        playback.report("a", Some(media("song", true, false)), true);
        assert_eq!(playback.take_changes(), []);
    }

    #[test]
    fn a_frame_that_goes_away_takes_its_sound_with_it() {
        let mut playback = Playback::default();
        playback.report("a", Some(media("song", true, false)), true);
        playback.take_changes();
        playback.keep(|_| false);
        assert_eq!(
            playback.take_changes(),
            [Change::Media(None), Change::Audible(false)]
        );
    }

    #[test]
    fn a_page_is_audible_as_long_as_one_document_is() {
        let mut playback = Playback::default();
        playback.report("a", None, true);
        playback.report("b", None, true);
        playback.take_changes();
        playback.report("a", None, false);
        assert_eq!(playback.take_changes(), []);
        playback.report("b", None, false);
        assert_eq!(playback.take_changes(), [Change::Audible(false)]);
    }
}
