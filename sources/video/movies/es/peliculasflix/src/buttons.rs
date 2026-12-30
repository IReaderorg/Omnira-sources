// SPDX-License-Identifier: GPL-3.0-or-later
//! A direct player reference is reselected by film, voice and option.
//! References are parsed only by the registry of supported file services.
use super::{
    BTreeMap, Edition, Fail, MetadataValue, Page, Request, Result, Site, SiteEs, Track, button,
    field, film, get, number, rows, variant, web,
};
use film_controls::{PASSIVE, coordinate::excluded, frames::Frames};
use omnira_regional_video::routing;

pub(super) fn read(html: &str) -> Result<Vec<web::Row>> {
    let locked = ":is(.disabled,.locked,[data-locked],[data-premium],.premium,.trailer,[aria-disabled=true],[hidden])";
    let selector = format!("li[data-server]:not({locked}):not({locked} *){PASSIVE}");
    rows(
        html,
        &selector,
        &[("", "data-server"), ("span", ""), ("", "")],
        64,
    )
}

pub(super) fn option(row: &web::Row) -> Option<(&'static str, &'static str, u32)> {
    let label = field(row, 1)?;
    let full = field(row, 2).unwrap_or(label);
    if excluded(label) || excluded(full) || full.len() > 256 {
        return None;
    }
    let (name, display) = variant(label)?;
    if variant(full)?.0 != name {
        return None;
    }
    let option = number(label);
    let fallback = number(full);
    if option.is_some() && fallback.is_some() && option != fallback {
        return None;
    }
    let lower = full.to_lowercase();
    let count = lower.matches("opción ").count() + lower.matches("opcion ").count();
    if count > 1 || (count == 1 && fallback.is_none()) {
        return None;
    }
    Some((name, display, option.or(fallback).unwrap_or(0)))
}

pub(super) fn language(key: &str) -> Option<String> {
    let (_, rest) = key.split_once('-')?;
    let (name, _) = rest.split_once('-')?;
    match name {
        "latino" => Some("es-419".into()),
        "castellano" => Some("es-ES".into()),
        "ingles" => Some("en".into()),
        _ => None,
    }
}

fn players(buttons: &[web::Row]) -> BTreeMap<String, (String, Frames)> {
    let mut groups = BTreeMap::<String, (String, Frames)>::new();
    for row in buttons {
        let Some((name, display, n)) = option(row) else {
            continue;
        };
        let Some(url) = field(row, 0).and_then(button) else {
            continue;
        };
        // ESPlay has its own typed API. No redirect through upload pages,
        // domain substitution, download exchange or speculative frame fetch.
        if !url.starts_with("https://") || url.contains("player.html#") || url.contains("nupload.")
        {
            continue;
        }
        let key = format!("frame-{name}-{n}");
        let (_, frames) = groups.entry(key).or_insert_with(|| {
            let title = if n == 0 {
                display.into()
            } else {
                format!("{display} {n}")
            };
            (title, Frames::default())
        });
        frames.push(&url, field(row, 2).unwrap_or(display), "movie");
    }
    groups
}

pub(super) fn append(
    path: &str,
    buttons: &[web::Row],
    tracks: &mut Vec<Track>,
    metadata: &mut BTreeMap<String, MetadataValue>,
) -> Result<()> {
    let slug = film(path)
        .and_then(|v| v.strip_prefix("pelicula/"))
        .ok_or(Fail::Permission)?;
    let (form, stem) = slug
        .strip_suffix('/')
        .map_or(("p", slug), |value| ("d", value));
    for (key, (name, group)) in players(buttons) {
        if group.into_tracks().is_empty() {
            continue;
        }
        let handle = format!("builtin.{key}.movie.{form}.{stem}");
        let mut track = Track::playback_server(&key, "video", &format!("Vídeo {name}"), &handle)?;
        track.edition = Some(name);
        track.language = language(&key);
        track.seekable = true;
        metadata.insert(
            format!("omnira.playback.provider.{key}"),
            MetadataValue {
                version: 1,
                values: BTreeMap::from([("origin".into(), SiteEs::BASE.into())]),
            },
        );
        tracks.push(track);
    }
    Ok(())
}

pub(super) fn selected(request: &Request, handle: &str, key: &str) -> Result<Page> {
    if !routing::ROUTING.supported() || request.cursor.is_some() {
        return Err(Fail::Unavailable);
    }
    let voice = key.strip_prefix("frame-").ok_or(Fail::Permission)?;
    super::provider(&format!("esplay-{voice}")).ok_or(Fail::Permission)?;
    let (form, slug) = handle
        .strip_prefix(&format!("builtin.{key}.movie."))
        .and_then(|s| s.split_once('.'))
        .ok_or(Fail::Permission)?;
    if slug.is_empty() || slug.contains('/') {
        return Err(Fail::Permission);
    }
    let suffix = match form {
        "d" => "/",
        "p" => "",
        _ => return Err(Fail::Permission),
    };
    let path = format!("pelicula/{slug}{suffix}");
    SiteEs::kind(&path)?;
    let html = get(&format!("{}/{path}", SiteEs::BASE))?;
    let (label, group) = players(&read(&html)?).remove(key).ok_or(Fail::Stale)?;
    let mut tracks = group.into_tracks();
    if tracks.is_empty() {
        return Err(Fail::Stale);
    }
    for track in &mut tracks {
        track.edition = Some(label.clone());
        track.language = language(key);
    }
    routing::selected(request, Edition::movie(), SiteEs::NAME, tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    fn row(url: &str, label: &str) -> web::Row {
        vec![
            Some(STANDARD.encode(url)),
            Some(label.into()),
            Some(label.into()),
        ]
    }

    #[test]
    fn one_language_can_mix_esplay_with_independent_public_services() {
        let buttons = [
            row(
                "https://pelisplus.esplay.io/player.html#alpha",
                "Latino Opción 1",
            ),
            row("https://goodstream.one/embed/Example7", "Latino Opción 1"),
            row("https://goodstream.one/embed/Example8", "Latino Opción 1"),
            row(
                "https://goodstream.one/embed/Example9",
                "Castellano Opción 2",
            ),
            row(
                "https://goodstream.one/embed/Example0",
                "Castellano Opción 3 Premium",
            ),
            row("https://unlisted.example.test/other", "Inglés Opción 4"),
        ];
        assert_eq!(super::super::servers(&buttons).len(), 1);
        let mut tracks = Vec::new();
        append(
            "pelicula/demo/",
            &buttons,
            &mut tracks,
            &mut BTreeMap::new(),
        )
        .expect("two authorized options");
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].language.as_deref(), Some("es-ES"));
        assert_eq!(tracks[1].language.as_deref(), Some("es-419"));
        assert_eq!(
            tracks[1].deferred_key.as_deref(),
            Some("links.v1.builtin.frame-latino-1.movie.d.demo")
        );
        assert_eq!(
            players(&buttons)
                .remove("frame-latino-1")
                .expect("Latino button")
                .1
                .into_tracks()
                .len(),
            2
        );
    }
}
