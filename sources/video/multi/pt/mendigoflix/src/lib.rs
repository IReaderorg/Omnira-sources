// SPDX-License-Identifier: GPL-3.0-or-later
//! Public site metadata and direct links only. Re-read the exact title
//! after selection so media URLs never become persisted episode handles.
use europe_video::{Fail, https};
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    content::Track,
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::playback::Links,
};
use std::collections::BTreeMap;

struct Site;
type MendigoFlix = Guest<Hosted<Site>, 2>;
omnira_source_sdk::export_extended_source!(MendigoFlix);

fn listing(section: &str, n: u32) -> String {
    let mut path = match section {
        "lancamentos" | "filmes" | "series" | "animes" => format!("/{section}"),
        genre => format!("/categoria/{genre}?ft=all"),
    };
    if n > 1 {
        path.push(if path.contains('?') { '&' } else { '?' });
        path.push_str(&format!("page={n}"));
    }
    format!("{}{path}", Site::BASE)
}

fn catalog(html: &str, page: Option<u32>) -> Result<BookPage> {
    let selector = if page.is_some() {
        "a.card, div.recs-grid a.rec-card"
    } else {
        ".grid .card, a.card"
    };
    let more = if let Some(n) = page {
        !rows(
            html,
            &format!(
                "a[rel=next], .page-numbers a[href$='page={}'], .pagination a[href$='page={}']",
                n + 1,
                n + 1
            ),
            &[("", "href")],
            1,
        )?
        .is_empty()
    } else {
        false
    };
    web::catalog::<Site>(
        html,
        selector,
        &[("", "href"), ("", "title"), ("img", "src"), ("img", "alt")],
        more,
    )
}

fn kind(path: &str) -> Option<&'static str> {
    let (group, slug) = web::route(path)
        .ok()?
        .trim_end_matches('/')
        .split_once('/')?;
    if slug.contains('/') || slug.is_empty() || path.len() > 168 {
        return None;
    }
    match group {
        "serie" | "tv" => Some("series"),
        "anime" => Some("anime"),
        "filme" => Some("movie"),
        _ => None,
    }
}

type Number = (u32, u32);
type Videos = BTreeMap<String, Track>;
const MOVIE: Number = (0, 0);

fn positive(value: &str) -> Option<u32> {
    if value.is_empty() || !value.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    value.parse().ok().filter(|v| (1..=999_999).contains(v))
}

fn episode_no(label: &str) -> Option<u32> {
    let lower = label.to_lowercase();
    let mut tokens = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    let mut found = None;
    while let Some(word) = tokens.next() {
        if matches!(word, "ep" | "episódio" | "episodio") {
            if found.is_some() {
                return None;
            }
            found = Some(positive(tokens.next()?)?);
        }
    }
    found
}

fn selected(target: &str) -> Option<(&str, Number)> {
    let (season, rest) = target.split_once('/')?;
    let (episode, path) = rest.split_once('/')?;
    let pair = if kind(path)? == "movie" {
        MOVIE
    } else {
        (positive(season)?, positive(episode)?)
    };
    (season == pair.0.to_string() && episode == pair.1.to_string()).then_some((path, pair))
}

fn video(url: &str, label: &str) -> Option<Track> {
    let lower = label.to_lowercase();
    if ["trailer", "teaser", "prévia", "preview", "premium"]
        .iter()
        .any(|s| lower.contains(*s))
    {
        return None;
    }
    let local;
    let url = if url.starts_with('/') && !url.starts_with("//") {
        local = format!("{}{url}", Site::BASE);
        &local
    } else {
        url
    };
    let url = https(url)?;
    let ext = url
        .split('?')
        .next()?
        .rsplit_once('.')?
        .1
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "mp4" | "m3u8") {
        return None;
    }
    let (audio, tag, edition) = match (lower.contains("dublad"), lower.contains("legendad")) {
        (true, false) => (Some("pt-BR"), "dub", Some("Dublado".to_owned())),
        (false, true) => (None, "sub", Some("Legendado".to_owned())),
        (false, false) => (None, "direct", None),
        (true, true) => return None,
    };
    let mut track = media::video(
        url,
        None,
        Site::NAME,
        media::quality(label),
        None,
        audio,
        tag,
    )?;
    track.edition = edition;
    Some(track)
}

fn videos(body: &str, film: bool, only: Option<Number>) -> Result<BTreeMap<Number, Videos>> {
    let mut index = BTreeMap::<Number, Videos>::new();
    let matchers = if film {
        if !rows(
            body,
            ".episode-list, .season-list, .seasons, [data-ep]",
            &[("", "class")],
            1,
        )?
        .is_empty()
        {
            return Err(Fail::Stale);
        }
        "button.bd-play[data-url], a[href*='.m3u8'], a[href*='.mp4']"
    } else {
        "button.bd-play[data-url], a.episode-card, .episode-item, .episode-link"
    };
    for row in rows(
        body,
        matchers,
        &[
            ("", "data-url"),
            ("", "href"),
            ("", "data-season"),
            ("", "data-ep"),
            (".ep-number, .number, .episode-number", ""),
            ("", ""),
            ("", "data-drm"),
            ("", "data-license"),
            ("", "class"),
        ],
        512,
    )? {
        if row.get(6).is_some_and(Option::is_some)
            || row.get(7).is_some_and(Option::is_some)
            || field(&row, 8).is_some_and(|s| {
                s.split_whitespace()
                    .any(|v| matches!(v, "trailer" | "disabled" | "locked" | "premium"))
            })
        {
            continue;
        }
        let label = field(&row, 5).unwrap_or_default();
        let pair = if film {
            MOVIE
        } else {
            let Some(season) = field(&row, 2).map_or(Some(1), positive) else {
                continue;
            };
            let Some(number) = field(&row, 3)
                .or_else(|| field(&row, 4))
                .map_or_else(|| episode_no(label), positive)
            else {
                continue;
            };
            (season, number)
        };
        if only.is_some_and(|n| n != pair) {
            continue;
        }
        let Some(url) = field(&row, 0).or_else(|| field(&row, 1)) else {
            continue;
        };
        let Some(track) = video(url, label) else {
            continue;
        };
        let group = index.entry(pair).or_default();
        if group
            .get(&track.key)
            .is_some_and(|prior| prior.url != track.url)
        {
            return Err(Fail::InvalidResponse);
        }
        group.insert(track.key.clone(), track);
        if group.len() > 32 {
            return Err(Fail::InvalidResponse);
        }
    }
    Ok(index)
}

impl Web for Site {
    const ID: &'static str = "org.omnira.pt.mendigoflix";
    const KEY: &'static str = "mendigoflix";
    const NAME: &'static str = "MendigoFlix";
    const LANG: &'static str = "pt";
    const BASE: &'static str = "https://mendigoflix.lol";
    const INFO: &'static str =
        "Filmes, séries e animes com vídeos diretos. Não abre players protegidos.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("lancamentos", "Lançamentos"),
        ("filmes", "Últimos filmes"),
        ("series", "Últimas séries"),
        ("animes", "Últimos animes"),
        ("acao", "Ação"),
        ("animacao", "Animação"),
        ("aventura", "Aventura"),
        ("comedia", "Comédia"),
        ("drama", "Drama"),
        ("fantasia", "Fantasia"),
        ("ficcao-cientifica", "Ficção científica"),
        ("romance", "Romance"),
        ("suspense", "Suspense"),
        ("terror", "Terror"),
        ("crime", "Crime"),
        ("misterio", "Mistério"),
        ("documentario", "Documentário"),
        ("familia", "Família"),
        ("faroeste", "Faroeste"),
        ("guerra", "Guerra"),
        ("historia", "História"),
        ("musica", "Musicais"),
        ("politica", "Política"),
        ("reality", "Reality"),
        ("cinema-tv", "Filmes para TV"),
        ("kids", "Infantil"),
        ("soap", "Novelas"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        catalog(&web::fetch::<Self>(&listing(section, n))?, Some(n))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page > 1 {
            return Ok(web::empty());
        }
        let q = encode_query_component(query).replace("%20", "+");
        catalog(
            &web::fetch::<Self>(&format!("{}/buscar?q={q}", Self::BASE))?,
            None,
        )
    }

    fn kind(path: &str) -> Result<&'static str> {
        kind(path).ok_or(Fail::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                (".syn, .description, .sinopse, .plot", ""),
                ("meta[property='og:image']", "content"),
                (".title", ""),
            ],
            Some("a.chip, .chip, .genre, .tags"),
        )
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let film = Self::kind(path)? == "movie";
        let mut episodes = vec![];
        for (season, episode) in videos(html, film, None)?.into_keys() {
            let title = if film {
                Self::details(path, html)?.title
            } else {
                format!("Episódio {episode}")
            };
            episodes.push(Episode {
                title,
                target: format!("{season}/{episode}/{path}"),
                number: (!film).then_some(episode),
                season: (!film).then(|| (season, format!("Temporada {season}"))),
            });
        }
        Ok(episodes)
    }

    fn playable(target: &str) -> bool {
        selected(target).is_some()
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (path, pair) = selected(target).ok_or(Fail::Permission)?;
        let html = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let tracks = videos(&html, pair == MOVIE, Some(pair))?
            .remove(&pair)
            .ok_or(Fail::Stale)?;
        for track in tracks.into_values() {
            links.add(track)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_seasons_never_rebind() {
        assert_eq!(selected("2/3/serie/rio"), Some(("serie/rio", (2, 3))));
        assert_eq!(selected("0/0/filme/rio"), Some(("filme/rio", MOVIE)));
        for bad in [
            "0/0/tv/rio",
            "1/1/filme/rio",
            "1/3/serie/..",
            "2/2/anime/a?extra=1",
            "2/02/serie/rio",
        ] {
            assert!(selected(bad).is_none());
        }
        assert_eq!(episode_no("Episódio 12 · 1080p"), Some(12));
        assert!(episode_no("Ep. 3 / Ep. 4").is_none());
    }

    #[test]
    fn public_video_only_and_stable_voice_identity() {
        let dub = video("https://cdn.example.org/a.mp4", "Dublado").expect("dubbed video");
        let sub = video("https://cdn.example.org/b.mp4", "Legendado").expect("subtitled video");
        assert_ne!(dub.key, sub.key);
        assert_eq!(
            dub.key,
            video("/b.mp4?rotated=1", "Dublado")
                .expect("refreshed dub")
                .key
        );
        for invalid in [
            "//cdn.example.org/r.mp4",
            "/embed/123",
            "/watch?id=a.mp4",
            "/video.mp4#1",
        ] {
            assert!(video(invalid, "").is_none());
        }
        assert!(video("/trailer.mp4", "Trailer").is_none());
    }
}
