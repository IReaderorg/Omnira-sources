// SPDX-License-Identifier: GPL-3.0-or-later
//! One selected article, no child requests. HTML landing pages, encrypted
//! wrappers and combined season downloads cannot stand in for an episode.
use super::{BOLLY, MLS, Row, Scope, Site, coordinate, pair, preview};
use crate::renditions;
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use serde_json::json;
use std::hash::{DefaultHasher, Hasher};

// Only fixed, public delivery labels. Never infer an audio language from
// the film's name or a CDN's filename.
pub(super) fn language(word: &str) -> Option<&'static str> {
    Some(match word {
        "hindi" => "hi",
        "bengali" | "bangla" => "bn",
        "english" => "en",
        "tamil" => "ta",
        "telugu" => "te",
        "kannada" => "kn",
        "malayalam" => "ml",
        "punjabi" => "pa",
        "marathi" => "mr",
        "gujarati" => "gu",
        "urdu" => "ur",
        "korean" => "ko",
        "japanese" => "ja",
        _ => return None,
    })
}

pub(super) fn delivery_word(word: &str) -> bool {
    let word = word.trim_matches(['(', ')', '[', ']', ',', '+']);
    language(word).is_some()
        || matches!(
            word,
            "4k" | "hd"
                | "360p"
                | "480p"
                | "720p"
                | "1080p"
                | "2160p"
                | "web-dl"
                | "webrip"
                | "hdrip"
                | "bluray"
                | "dvdrip"
                | "dual"
                | "multi"
                | "audio"
                | "dubbed"
        )
}

pub(super) fn excluded(text: &str) -> bool {
    text.contains("18+")
        || text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|token| {
                matches!(
                    token.to_ascii_lowercase().as_str(),
                    "adult" | "nsfw" | "xxx" | "unrated"
                )
            })
}

pub(super) fn audio(label: &str) -> (Option<&'static str>, Option<&'static str>) {
    let text = label.to_ascii_lowercase();
    let mut languages = text
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter_map(language);
    let first = languages.next();
    if text.contains("dual audio") {
        return (None, Some("Dual audio"));
    }
    if text.contains("multi audio") {
        return (None, Some("Multi audio"));
    }
    let single = first.filter(|&code| languages.all(|other| other == code));
    if text.contains("dubbed") {
        (single, Some("Dubbed"))
    } else if text.contains("audio") {
        (single, None)
    } else {
        (None, None)
    }
}

pub(super) fn public_control(text: &str) -> bool {
    !text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| {
            matches!(
                token.to_ascii_lowercase().as_str(),
                "private" | "protected" | "premium" | "locked" | "login" | "token" | "unlock"
            )
        })
}

fn caption_label(label: &str) -> bool {
    label.split(|c: char| !c.is_ascii_alphabetic()).any(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "cc" | "sdh" | "subtitle" | "subtitles" | "caption" | "captions"
        )
    })
}

fn subtitle_language(label: &str) -> Option<&'static str> {
    if !caption_label(label) {
        return None;
    }
    let text = label.to_ascii_lowercase();
    let mut languages = text
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter_map(language);
    let first = languages.next()?;
    languages.all(|other| other == first).then_some(first)
}

fn numbered(word: &str, prefix: &str) -> bool {
    word.strip_prefix(prefix)
        .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
}

impl Scope {
    pub(super) fn permits(self, label: &str, path: &str) -> bool {
        let expected = match self {
            Self::Season(s, e) | Self::Episode(s, e) => Some((s, e)),
            Self::Film => None,
        };
        let mut selected = !matches!(self, Self::Season(..));
        for value in [label, path] {
            if preview(value) || excluded(value) {
                return false;
            }
            let lower = value.to_ascii_lowercase();
            let mut words = lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|v| !v.is_empty())
                .peekable();
            while let Some(word) = words.next() {
                if matches!(
                    word,
                    "sample"
                        | "combined"
                        | "pack"
                        | "batch"
                        | "zip"
                        | "episodes"
                        | "drm"
                        | "locked"
                        | "premium"
                        | "login"
                        | "embed"
                        | "player"
                        | "trailer"
                ) {
                    return false;
                }
                // These adapters have no special-season route. Do not let a
                // conflicting special or 2x03 marker inherit an episode heading.
                if matches!(word, "specials" | "ova" | "teaser" | "promo")
                    || numbered(word, "sp")
                    || word == "special" && words.peek().is_some_and(|v| coordinate(v).is_some())
                {
                    return false;
                }
                let (season, episode) = match word {
                    tag if tag.split_once('x').is_some_and(|(s, e)| {
                        (1..=2).contains(&s.len())
                            && s.bytes().all(|b| b.is_ascii_digit())
                            && e.starts_with(|c: char| c.is_ascii_digit())
                    }) =>
                    {
                        let Some((s, e)) = tag.split_once('x') else {
                            return false;
                        };
                        let (Some(s), Some(e)) = (coordinate(s), coordinate(e)) else {
                            return false;
                        };
                        (Some(s), Some(e))
                    }
                    "season" => (words.next().and_then(coordinate), None),
                    "episode" | "ep" => (None, words.next().and_then(coordinate)),
                    tag if numbered(tag, "season") => (coordinate(&tag[6..]), None),
                    tag if numbered(tag, "episode") => (None, coordinate(&tag[7..])),
                    tag if numbered(tag, "s") && tag.contains(['e', 'x']) => {
                        let Some((s, e)) = pair(tag) else {
                            return false;
                        };
                        (Some(s), Some(e))
                    }
                    tag if numbered(tag, "s") => (coordinate(&tag[1..]), None),
                    tag if numbered(tag, "ep") => (None, coordinate(&tag[2..])),
                    tag if numbered(tag, "e") => (None, coordinate(&tag[1..])),
                    _ => continue,
                };
                let Some((s, e)) = expected else { return false };
                if season.is_none() && episode.is_none()
                    || season.is_some_and(|n| n != s)
                    || episode.is_some_and(|n| n != e)
                    || words.peek().is_some_and(|v| {
                        matches!(*v, "to" | "through") || v.bytes().all(|c| c.is_ascii_digit())
                    })
                {
                    return false;
                }
                selected |= episode.is_some();
            }
        }
        selected
    }
}

fn direct(site: Site, href: &str) -> Option<(String, usize)> {
    if href.len() > 2048 || href.contains(['?', '#', '\\']) || href.starts_with("//") {
        return None;
    }
    let url = if href.starts_with('/') {
        format!("{}{href}", site.base())
    } else {
        href.to_owned()
    };
    let origin = renditions::candidate(&url)?;
    let path = &url[origin.len() + 1..];
    if path.split('/').any(|part| matches!(part, "" | "." | ".."))
        || path.replace("%20", " ").contains('%')
    {
        return None;
    }
    let start = origin.len();
    Some((url, start))
}

fn bolly_quality(text: &str) -> Option<&str> {
    if text.len() > 256
        || !Scope::Film.permits(text, "")
        || text.to_ascii_lowercase().contains("download")
    {
        return None;
    }
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "480p" | "720p" | "1080p" | "2160p"
            )
        })
}

pub(super) fn emit(
    site: Site,
    scope: Scope,
    rows: &[Row],
    links: &mut Links,
) -> Result<(), Failure> {
    let kind = if scope == Scope::Film {
        "movie"
    } else {
        "series"
    };
    super::super::film::direct(routed(site, kind, scope, rows, links)?)
}

pub(super) fn routed(
    site: Site,
    kind: &str,
    scope: Scope,
    rows: &[Row],
    links: &mut Links,
) -> Result<super::super::film::Choices, Failure> {
    let mut choices = super::super::film::Choices::default();
    let mut streams = Vec::new();
    let mut captions = Vec::new();
    let mut heading = None;
    let mut in_section = site != MLS;
    for row in rows {
        let [href, Some(label), language, mime] = row.as_slice() else {
            continue;
        };
        let Some(href) = href else {
            if site == BOLLY {
                heading = bolly_quality(label).map(|_| label.as_str());
            } else if site == MLS {
                in_section = label.eq_ignore_ascii_case("Download Now");
            }
            continue;
        };
        if !in_section
            || site == BOLLY && scope == Scope::Film && heading.is_none()
            || label.len() > 512
            || !public_control(label)
            || !public_control(href)
        {
            continue;
        }
        // FastDLServer file handles use a fixed query shape. Movies arrive
        // under a quality heading, while series and mapped anime have an
        // explicit episode label already checked by steps::episode_files.
        if site == BOLLY
            && let Some(asset) = crate::file_button::fastdl_key(href)
        {
            if !caption_label(label)
                && language.is_none()
                && scope.permits(label, "")
                && mime.as_deref().is_none_or(|s| s == "text/html")
            {
                let track = omnira_regional_video::routing::by_origin(
                    "listed-file",
                    "FastDLServer",
                    crate::file_button::FASTDL,
                    &asset,
                )?;
                let delivery = super::steps::with_delivery(label, heading.unwrap_or_default());
                let (lang, edition) = audio(&delivery);
                choices.offer(
                    track,
                    &[&json!({"quality":delivery, "lang":lang, "edition":edition})],
                );
            }
            continue;
        }
        let Some((url, start)) = direct(site, href) else {
            continue;
        };
        let path = &url[start..];
        let delivery;
        let label = if let Some(group) = heading
            && !path.ends_with(".srt")
            && !path.ends_with(".vtt")
        {
            delivery = super::steps::with_delivery(label, group);
            delivery.as_str()
        } else {
            label.as_str()
        };
        // Check episode coordinates before delegating an exact file-page
        // reference. A path prefix is not a title or an episode qualifier.
        let player = super::super::film::player_origin(&url);
        let asset = if player {
            path.rsplit('/')
                .next()
                .unwrap_or(path)
                .trim_start_matches("embed-")
        } else {
            path.strip_prefix("/embed-")
                .or_else(|| path.strip_prefix("/web/embed/file/"))
                .unwrap_or(path)
        };
        if site != super::AKWAM
            && mime.as_deref().is_none_or(|s| s == "text/html")
            && scope.permits(label, "")
            && scope.permits(label, asset)
            && !caption_label(label)
        {
            let (lang, edition) = audio(label);
            let hint = json!({"quality": label, "lang": lang, "edition": edition});
            if player {
                if (site != super::DRIVE || scope != Scope::Film)
                    && let Some(track) = super::super::film::player(&url, kind)
                {
                    choices.offer(track, &[&hint]);
                }
            } else if let Some(track) = crate::csx_file_players::proposed(&url) {
                if site != super::DRIVE
                    || scope != Scope::Film
                    || matches!(track.label.as_str(), "HubCloud" | "GDFlix" | "GDLink")
                {
                    choices.offer(track, &[&hint]);
                }
            } else if site != super::DRIVE || scope != Scope::Film {
                choices.consider(&url, &[&hint]);
            }
        }
        // extractMdrive is only a directory of named resolver choices.
        // An external resolver reference never grants direct delivery.
        if player
            || super::super::film::named_page(&url)
            || site == super::DRIVE && scope == Scope::Film
            || matches!(site, super::MOD | super::TOP | super::hdhub::SITE)
                && &url[..start] != site.base()
        {
            continue;
        }
        if !scope.permits(label, &path.replace("%20", " ")) {
            continue;
        }
        let Some((_, extension)) = path.rsplit_once('.') else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        let mut id = DefaultHasher::new();
        id.write(url.as_bytes());
        let mut item = json!({"url":url, "id":id.finish(), "type":mime});
        match extension.as_str() {
            "mp4" | "webm" | "m3u8" | "mpd" => {
                if caption_label(label)
                    || mime.as_deref().is_some_and(|v| {
                        !matches!(
                            v,
                            "video/mp4"
                                | "video/webm"
                                | "application/dash+xml"
                                | "application/vnd.apple.mpegurl"
                                | "application/x-mpegurl"
                        )
                    })
                {
                    continue;
                }
                // Shared collection projects only a validated quality token
                // from this hint, never an arbitrary row label or file name.
                item["title"] = json!(label);
                item["description"] = json!(path.rsplit('/').next());
                let (lang, edition) = audio(label);
                item["lang"] = json!(lang);
                item["edition"] = json!(edition);
                item["server"] = json!(site.name);
                streams.push(item);
            }
            "srt" | "vtt" => {
                let Some(lang) = language.as_deref().or_else(|| subtitle_language(label)) else {
                    continue;
                };
                if !(2..=35).contains(&lang.len())
                    || !lang.split('-').all(|part| {
                        (1..=8).contains(&part.len())
                            && part.bytes().all(|b| b.is_ascii_alphanumeric())
                    })
                    || mime.as_deref().is_some_and(|v| {
                        !matches!(v, "text/vtt" | "text/srt" | "application/x-subrip")
                    })
                {
                    continue;
                }
                item["lang"] = json!(lang);
                item["label"] = json!(renditions::caption_label(label));
                // A sidecar can name a particular cut independently of
                // its text language. Never attach it to another cut.
                item["edition"] = json!(audio(label).1);
                captions.push(item);
            }
            _ => {}
        }
    }
    let direct = if streams.is_empty() {
        false
    } else {
        // A season list requires each link to identify the selected
        // episode. A movie page has no such common-caption guarantee.
        let collect = match scope {
            Scope::Season(..) => super::super::collect_episode,
            _ => super::super::collect,
        };
        match collect(&streams, &captions, links) {
            Ok(()) => true,
            Err(Failure::Unavailable) if !choices.tracks.is_empty() => false,
            Err(error) => return Err(error),
        }
    };
    choices.finish(direct)
}

#[cfg(test)]
mod selected_tests {
    use super::*;
    use crate::builtin::resolvers::regional::{DRIVE, SKY};

    fn row(label: &str, url: &str) -> Row {
        vec![Some(url.into()), Some(label.into()), None, None]
    }

    #[test]
    fn mirrors_are_limited_to_the_same_episode_and_do_not_replace_direct_links() {
        let scope = Scope::Season(2, 3);
        let good = row("Episode 3", "https://send.now/Example1");
        let wrong = row("Episode 4", "https://send.now/Other123");
        let mut links = Links::default();
        let second = row(
            "Episode 3 Hindi audio 720p",
            "https://vcloud.fit/file/Example2",
        );
        let file = row("Episode 3", "https://media.example.org/main.mp4");
        let choices = routed(
            SKY,
            "series",
            scope,
            &[wrong, good, second, file],
            &mut links,
        )
        .unwrap();
        assert!(choices.direct);
        assert_eq!(choices.tracks.len(), 2);
        assert_eq!(
            choices.tracks[0].deferred_key.as_deref(),
            Some("extract/org.omnira.en.sendnowpublic/public1.Example1")
        );
        assert_eq!(
            choices.tracks[1].deferred_key.as_deref(),
            Some("extract/host/vcloud.fit/csx1.file.Example2")
        );
        assert_eq!(choices.tracks[1].language.as_deref(), Some("hi"));
        assert!(
            choices
                .tracks
                .iter()
                .all(|t| t.url.is_none() && !t.download && !t.cast)
        );
    }

    #[test]
    fn bolly_film_audio_only_applies_to_its_own_quality_section() {
        let anchors = [
            vec![None, Some("720p Hindi Dubbed".into()), None, None],
            row("Watch", "https://vidnest.io/embed/River009"),
            vec![None, Some("1080p English audio".into()), None, None],
            row("Watch", "https://vidnest.io/embed/River010"),
        ];
        let options = routed(BOLLY, "movie", Scope::Film, &anchors, &mut Links::default()).unwrap();
        assert_eq!(options.tracks.len(), 2);
        let dubbed = options
            .tracks
            .iter()
            .find(|t| t.language.as_deref() == Some("hi"))
            .unwrap();
        assert_eq!(dubbed.edition.as_deref(), Some("Dubbed"));
        assert!(dubbed.label.contains("720p"));
        assert!(
            options
                .tracks
                .iter()
                .any(|t| t.language.as_deref() == Some("en")
                    && t.label.contains("1080p")
                    && t.edition.is_none())
        );
    }

    #[test]
    fn installed_frames_preserve_the_selected_work_kind_and_episode() {
        let anchors = [
            row(
                "Episode 3 Hindi audio 720p",
                "https://sendvid.com/embed/River009",
            ),
            row("Episode 3", "https://csst.online/embed/River009"),
            row("Episode 4", "https://sendvid.com/embed/River004"),
            row("Episode 3", "https://sendvid.com/embed/other.mp4"),
            row("Episode 3", "https://rozgarlelo.modiplay.xyz/River009"),
            row("Episode 3", "https://vcloud.fit/file/River008"),
            row("Episode 3", "https://media.example.org/S02E03.mp4"),
        ];
        for (kind, expected, excluded) in [
            ("series", "org.omnira.es.sendvid", "org.omnira.uk.csst"),
            ("anime", "org.omnira.uk.csst", "org.omnira.es.sendvid"),
        ] {
            let mut links = Links::default();
            let picks = routed(
                super::super::VEGA,
                kind,
                Scope::Episode(2, 3),
                &anchors,
                &mut links,
            )
            .unwrap();
            assert!(picks.direct);
            let handles: Vec<_> = picks
                .tracks
                .iter()
                .filter_map(|t| t.deferred_key.as_deref())
                .collect();
            assert!(handles.iter().any(|h| h.contains(expected)));
            assert!(handles.iter().any(|h| h.contains("org.omnira.en.modiplay")));
            assert!(handles.iter().any(|h| h.contains("csx1.file.River008")));
            assert!(
                !handles
                    .iter()
                    .any(|h| h.contains(excluded) || h.contains("River004"))
            );
            assert!(
                picks
                    .tracks
                    .iter()
                    .all(|t| t.url.is_none() && !t.cast && !t.download)
            );
        }
    }

    #[test]
    fn mdrive_uses_only_exact_named_services_for_films() {
        let anchors = [
            row("720p", "https://hubcloud.in/file/Unit01"),
            row("1080p", "https://gdflix.io/drive/Unit02"),
            row("Episode 2", "https://gdflix.io/drive/Other1"),
            row("Trailer", "https://gdlink.dev/file/Other2"),
            row("Unrelated", "https://hubcloud.in.invalid/file/Other3"),
            row("Other", "https://vcloud.fit/file/Other4"),
            row("Locked", "https://hubcloud.in/file/Other5"),
            row("Unknown", "https://media.example.org/other.mp4"),
        ];
        let choices = routed(DRIVE, "movie", Scope::Film, &anchors, &mut Links::default()).unwrap();
        assert!(!choices.direct);
        assert_eq!(choices.tracks.len(), 2);
        assert_eq!(choices.tracks[0].label, "GDFlix 1080p");
        assert_eq!(choices.tracks[1].label, "HubCloud 720p");
    }
}
