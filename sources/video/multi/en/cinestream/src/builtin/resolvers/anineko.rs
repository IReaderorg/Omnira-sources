// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1, invokeAnineko. Separate clear data-video files and
//! reviewed extractor references. Never fetch the embed in this guest.
use super::{anime_choices::Servers, anime_direct, anizone};
use crate::renditions;
use omnira_source_sdk::{capabilities::Failure, host::utilities, templates::playback::Links};
use serde_json::{Value, json};

pub(super) const ORIGIN: &str = "https://anineko.to";
pub(super) const NAME: &str = "Anineko";
type Row = Vec<Option<String>>;

fn episode_page(name: &str, episode: u32, body: &Value) -> Result<String, Failure> {
    if !renditions::direct(body) || body.get("success").is_some_and(|v| v != true) {
        return Err(Failure::Unavailable);
    }
    let rows = body["results"]
        .as_array()
        .filter(|r| r.len() <= 128)
        .ok_or(Failure::InvalidResponse)?;
    let mut selected = None;
    for row in rows {
        if row["title"]
            .as_str()
            .and_then(anizone::normalized)
            .as_deref()
            != Some(name)
        {
            continue;
        }
        if !renditions::direct(row) || row["meta"].as_str().is_some_and(anizone::preview) {
            return Err(Failure::Unavailable);
        }
        let raw = row["url"].as_str().ok_or(Failure::InvalidResponse)?;
        let slug = raw
            .strip_suffix('/')
            .unwrap_or(raw)
            .strip_prefix('/')
            .ok_or(Failure::Permission)?;
        if slug.len() > 384
            || anizone::preview(slug)
            || slug.split('/').any(|part| {
                part.is_empty()
                    || part.starts_with("ep-")
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            })
        {
            return Err(Failure::Permission);
        }
        if selected.replace(slug).is_some_and(|prev| prev != slug) {
            return Err(Failure::Unavailable);
        }
    }
    let slug = selected.ok_or(Failure::Unavailable)?;
    Ok(format!("{ORIGIN}/{slug}/ep-{episode}"))
}

// Only a literal public VTT and its own paired language are recognized.
// Do not unwrap a player, decode a nested stream or rewrite a signed URL.
fn cues(query: &str) -> Option<Vec<Value>> {
    // Pair numbered cN_file with its own cN_label. Never infer a language
    // from a different entry or from the video's sub/dub badge.
    let mut files = [None; 9];
    let mut labels = [None; 9];
    for pair in query.split('&') {
        let (field, value) = pair.split_once('=')?;
        let slot = match field {
            "sub" => &mut files[0],
            "sub_1" => &mut labels[0],
            _ => {
                let (number, attr) = field.strip_prefix('c')?.split_once('_')?;
                let n = match number.as_bytes() {
                    [digit @ b'1'..=b'8'] => usize::from(*digit - b'0'),
                    _ => return None,
                };
                match attr {
                    "file" => &mut files[n],
                    "label" => &mut labels[n],
                    _ => return None,
                }
            }
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    let mut out = Vec::new();
    for (file, label) in files.into_iter().zip(labels) {
        let Some(url) = file else {
            if label.is_some() {
                return None;
            }
            continue;
        };
        if !url.ends_with(".vtt") || url.contains('?') {
            return None;
        }
        let id = anime_direct::media_id(url)?;
        let lang = match label {
            Some(value) => anime_direct::language(value)?,
            None => "und",
        };
        out.push(json!({"url":url,"lang":lang,"id":id}));
    }
    (!out.is_empty()).then_some(out)
}

fn button_name(label: Option<&str>, tag: Option<&str>) -> String {
    let Some(label) = label else {
        return NAME.into();
    };
    let text = tag
        .and_then(|badge| label.strip_suffix(badge))
        .unwrap_or(label)
        .trim();
    let Some(code) = anime_direct::code(text) else {
        return NAME.into();
    };
    if code.len() > 24
        || !code.starts_with(|c: char| c.is_ascii_alphabetic())
        || anime_direct::edition(code).is_some()
        || code.eq_ignore_ascii_case(NAME)
    {
        return NAME.into();
    }
    format!("{NAME} / {code}")
}

#[cfg(test)]
fn files(episode: u32, rows: &[Row], links: &mut Links) -> Result<(), Failure> {
    sources(episode, rows, links, &mut Servers::default())
}

fn sources(
    episode: u32,
    rows: &[Row],
    links: &mut Links,
    options: &mut Servers,
) -> Result<(), Failure> {
    let mut streams = Vec::new();
    let mut captions = Vec::new();
    for row in rows {
        let [
            Some(raw),
            tag,
            number,
            label,
            drm,
            preview,
            trailer,
            headers,
            proxy,
        ] = row.as_slice()
        else {
            continue;
        };
        if number
            .as_deref()
            .is_some_and(|n| super::coordinate(n) != Some(episode))
            || label.as_deref().is_some_and(anizone::preview)
            || headers.is_some()
            || [drm, preview, trailer, proxy]
                .iter()
                .any(|v| v.as_deref().is_some_and(|s| !matches!(s, "false" | "0")))
        {
            continue;
        }
        let Some(origin) = renditions::candidate(raw) else {
            continue;
        };
        let caption = raw.split_once('?').and_then(|(_, query)| cues(query));
        let identity = if caption.is_some() {
            raw.split('?').next().unwrap_or_default()
        } else {
            raw
        };
        let path = identity.split('?').next().unwrap_or_default();
        let file = path.rsplit('/').next().unwrap_or_default();
        if !anime_direct::same_episode(file, Some(episode))
            || label
                .as_deref()
                .is_some_and(|s| s.len() > 512 || !anime_direct::same_episode(s, Some(episode)))
        {
            continue;
        }
        let edition = match tag.as_deref().map(str::trim) {
            Some(s) => match anime_direct::edition(s) {
                Some(edition) => Some(edition),
                None => continue,
            },
            None => None,
        };
        let name = button_name(label.as_deref(), tag.as_deref());
        if options.offer(
            raw,
            episode,
            (name != NAME).then_some(name.as_str()),
            edition,
            None,
            None,
        ) {
            continue;
        }
        let Some(id) = anime_direct::media_id(identity) else {
            continue;
        };
        // Only a fully recognized caption-only query is player metadata.
        // Never send those other origins to the video CDN, and never
        // rewrite a signed or unknown query to make a URL pass review.
        let stream = json!({"id":id,"url":identity,"name":label,"server":name,"edition":edition});
        if !renditions::offered(std::slice::from_ref(&stream), &[origin]) {
            continue;
        }
        streams.push(stream);
        captions.push(caption.unwrap_or_default());
    }
    // A segment's captions apply to all renditions. Never transfer a
    // different button's subtitle (including an embed's) to another file.
    let mut sets = captions.into_iter();
    let mut common = sets.next().unwrap_or_default();
    for other in sets {
        common.retain(|value| other.contains(value));
    }
    super::collect_episode(&streams, &common, links)
}

pub(super) fn resolve(title: &str, id: &str, links: &mut Links) -> Result<(), Failure> {
    selected(title, id, links, &mut Servers::default())
}

pub(super) fn selected(
    title: &str,
    id: &str,
    links: &mut Links,
    options: &mut Servers,
) -> Result<(), Failure> {
    let episode = anime_direct::episode(id)?.ok_or(Failure::Unsupported)?;
    let name = anizone::normalized(title)
        .filter(|_| !anizone::preview(title))
        .ok_or(Failure::Unavailable)?;
    let search = utilities::query(&format!("{ORIGIN}/ajax/search"), "q", title)
        .map_err(|_| Failure::InvalidResponse)?;
    let page = {
        let body = super::get(&search)?;
        if body.len() > 256 * 1024 {
            return Err(Failure::InvalidResponse);
        }
        let rows: Value = serde_json::from_str(&body).map_err(|_| Failure::InvalidResponse)?;
        episode_page(&name, episode, &rows)?
    };
    let rows = utilities::html_rows(
        &super::get(&page)?,
        "button.server-video[data-video]:not([hidden]):not([data-locked]):not([data-premium]):not([data-token]):not([data-protected]):not([data-private])",
        &[
            ("", "data-video"),
            ("span", ""),
            ("", "data-episode"),
            ("", ""),
            ("", "data-drm"),
            ("", "data-preview"),
            ("", "data-trailer"),
            ("", "data-headers"),
            ("", "data-proxy"),
        ],
        64,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    sources(episode, &rows, links, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    #[test]
    fn only_one_exact_public_work_can_select_an_episode() {
        let search =
            |hits: Value| episode_page("river light", 7, &json!({"success":true,"results":hits}));
        let exact = json!({"title":"River Light","url":"/show/river-light"});
        let page = search(json!([{"title":"River Light 2","url":"/show/sequel"},exact])).unwrap();
        assert_eq!(page, format!("{ORIGIN}/show/river-light/ep-7"));
        assert!(search(json!([exact,{"title":"River Light","url":"/show/remake"}])).is_err());
        for bad in [
            "/show/../bad",
            "//elsewhere.example.org/title",
            "/show/%2fprivate",
            "/show/other?name=river",
            "/show/river/ep-8",
            "/show/preview",
        ] {
            assert!(search(json!([{"title":"River Light","url":bad}])).is_err());
        }
        assert!(search(json!([{"title":"River Light Season 2","url":"/show/later"}])).is_err());
    }

    #[test]
    fn captions_belong_only_to_the_approved_direct_choices() {
        for bad in [
            "sub_1=fr&sub=https://cc.example.org/p1.vtt&sub=https://cc.example.org/p2.vtt",
            "sub=https://cc.example.org/file.vtt&c1_label=fr",
            "sub=https://cc.example.org/file.vtt&redirect=https://other.example.org/",
            "sub=http://cc.example.org/file.vtt",
            "sub=https://127.0.0.1/file.vtt",
        ] {
            assert!(cues(bad).is_none());
        }
        let rows = [
            button(
                "https://video.example.org/ep7.mp4?c1_file=https://cc.example.org/es.vtt&c1_label=es",
            ),
            button(
                "https://media.example.org/ep7.mp4?c1_file=https://cc.example.org/de.vtt&c1_label=de",
            ),
        ];
        let mut links = Links::default();
        files(7, &rows, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks.iter().all(|track| track.kind == "video"));
    }

    fn button(url: &str) -> Row {
        vec![
            Some(url.into()),
            Some("SUB".into()),
            Some("7".into()),
            Some("720p".into()),
            None,
            None,
            None,
            None,
            None,
        ]
    }

    #[test]
    fn a_shared_caption_keeps_its_own_language_across_servers() {
        let mut first = button(
            "https://video.example.org/ep7.mp4?c1_file=https://cc.example.org/a.vtt&c1_label=English&c2_file=https://cc.example.org/b.vtt&c2_label=es",
        );
        first[3] = Some("NorthSUB".into());
        let mut second = button(
            "https://backup.example.org/ep7.mp4?c1_file=https://cc.example.org/b.vtt&c1_label=es",
        );
        second[1] = Some("DUB".into());
        second[3] = Some("West DUB".into());
        let mut links = Links::default();
        files(7, &[first, second], &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 3);
        assert_eq!(
            tracks[0].url.as_deref(),
            Some("https://video.example.org/ep7.mp4")
        );
        assert_eq!(
            tracks[1].url.as_deref(),
            Some("https://backup.example.org/ep7.mp4")
        );
        assert_eq!(tracks[0].server.as_deref(), Some("Anineko / North"));
        assert_eq!(tracks[1].server.as_deref(), Some("Anineko / West"));
        assert_eq!(tracks[1].edition.as_deref(), Some("dub"));
        assert_eq!(tracks[2].language.as_deref(), Some("es"));
        assert_eq!(
            tracks[2].url.as_deref(),
            Some("https://cc.example.org/b.vtt")
        );
    }

    #[test]
    fn mixed_queries_never_launder_a_nested_origin_or_strip_a_signature() {
        let mut links = Links::default();
        let rows = [
            button("https://video.example.org/ep7.mp4?sub=https://cc.example.org/de.vtt&token=x"),
            button("https://video.example.org/ep7.m3u8?expires=700&sig=abc"),
        ];
        files(7, &rows, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].url.as_deref(), rows[1][0].as_deref());
    }

    #[test]
    fn an_embed_cannot_supply_captions_or_replace_a_direct_file() {
        let embedded = button(
            "https://player.example.org/embed/stream?sub=https://cc.example.org/foreign.vtt",
        );
        let mut stale = button("https://video.example.org/wrong.mp4");
        stale[2] = Some("17".into());
        let mut drm = button("https://video.example.org/locked.mp4");
        drm[4] = Some("true".into());
        let rows = [
            embedded,
            stale,
            drm,
            button("https://video.example.org/ep7.m3u8?sub=https://cc.example.org/de.vtt&sub_1=de"),
        ];
        assert!(matches!(
            files(7, &rows[..3], &mut Links::default()),
            Err(Failure::Unavailable)
        ));
        let mut links = Links::default();
        files(7, &rows, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].language.as_deref(), Some("de"));
        assert_eq!(
            tracks[1].url.as_deref(),
            Some("https://cc.example.org/de.vtt")
        );
        assert!(tracks.iter().all(|track| !track.cast && !track.download));
    }

    #[test]
    fn only_selected_episode_buttons_can_delegate_without_cue_transfer() {
        let mut blocked = button("https://send.now/River777");
        blocked[7] = Some("headers".into());
        let mut other = button("https://send.now/River778");
        other[2] = Some("8".into());
        let rows = [
            other,
            blocked,
            button("https://send.now/River779"),
            button("https://vidoza.net/embed-River101.html"),
            button("https://video.example.org/ep7.mp4?sub=https://cc.example.org/es.vtt&sub_1=es"),
        ];
        let mut links = Links::default();
        let mut options = Servers::default();
        sources(7, &rows, &mut links, &mut options).unwrap();
        let groups = options
            .segments(links.segment(Edition::anime(), "renditions"), true, true)
            .unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].tracks[1].language.as_deref(), Some("es"));
        assert_eq!(groups[1].tracks.len(), 2);
        assert_eq!(
            groups[1].tracks[0].deferred_key.as_deref(),
            Some("extract/org.omnira.en.sendnowpublic/public1.River779")
        );
        assert_eq!(groups[1].tracks[1].edition.as_deref(), Some("sub"));
    }
}
