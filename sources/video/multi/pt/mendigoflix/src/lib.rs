// SPDX-License-Identifier: GPL-3.0-or-later
//! Public site metadata and direct links only. Re-read the exact title
//! after selection so media URLs never become persisted episode handles.
use europe_video::{Fail, https};
use omnira_regional_video::{
    Guest, episode, media,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    content::Track,
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::playback::Links,
};
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hasher},
};

struct Site;
type MendigoFlix = Guest<Hosted<Site>, 5>;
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

fn catalog(html: &str, page: Option<(&str, u32)>) -> Result<BookPage> {
    let selector = if page.is_some() {
        "a.card, div.recs-grid a.rec-card"
    } else {
        ".grid .card a[href], a.card[href]"
    };
    let more = if let Some((section, n)) = page.filter(|(_, n)| *n < 1000) {
        let current = listing(section, n);
        let next = listing(section, n + 1);
        let short = format!("?page={}", n + 1);
        rows(
            html,
            "a[rel=next], .page-numbers a[href*='page='], .pagination a[href*='page=']",
            &[("", "href")],
            64,
        )?
        .iter()
        .any(|row| {
            field(row, 0).is_some_and(|href| {
                href == short || web::direct_url(&current, href).as_deref() == Some(next.as_str())
            })
        })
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

fn check_page(path: &str, body: &str) -> Result<()> {
    for row in rows(body, "link[rel=canonical]", &[("", "href")], 2)? {
        let target = field(&row, 0).and_then(web::path::<Site>);
        if target.map(|p| p.trim_end_matches('/')) != Some(path.trim_end_matches('/')) {
            return Err(Fail::Stale);
        }
    }
    Ok(())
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
const MOVIE: Number = (0, 0);

// A rendition may have several anonymous origins. Reserve a conflicting
// origin even after dropping its track so a repeated control cannot revive it.
#[derive(Default)]
struct Videos(BTreeMap<(String, String), Option<Track>>);

impl Videos {
    fn add(&mut self, track: Track) -> Result<()> {
        let host = track
            .url
            .as_deref()
            .and_then(|url| url.strip_prefix("https://"))
            .and_then(|rest| rest.split_once('/'))
            .map(|(host, _)| host)
            .ok_or(Fail::InvalidResponse)?;
        self.0
            .entry((track.key.clone(), host.to_owned()))
            .and_modify(|slot| {
                if slot.as_ref().is_some_and(|prior| prior.url != track.url) {
                    *slot = None;
                }
            })
            .or_insert(Some(track));
        if self.0.len() > 32 {
            return Err(Fail::InvalidResponse);
        }
        Ok(())
    }

    fn tracks(self) -> Vec<Track> {
        let mut result = Vec::new();
        let mut previous = String::new();
        let mut mirror = 0;
        for ((key, host), slot) in self.0 {
            let Some(mut track) = slot else { continue };
            if previous == key {
                let mut hash = DefaultHasher::new();
                hash.write(host.as_bytes());
                track
                    .key
                    .push_str(&format!(":mirror-{:016x}", hash.finish()));
                mirror += 1;
                track.server = Some(format!("{} {mirror}", Site::NAME));
            } else {
                previous = key;
                mirror = 1;
            }
            result.push(track);
        }
        result
    }
}

fn positive(value: &str) -> Option<u32> {
    if value.is_empty() || !value.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    value.parse().ok().filter(|v| (1..=999_999).contains(v))
}

fn coordinates(
    season: Option<&str>,
    episode: Option<&str>,
    nested: Option<&str>,
    label: &str,
) -> Option<Number> {
    let label = label
        .to_lowercase()
        .replace("temporada", "season")
        .replace("episódio", "episode")
        .replace("episodio", "episode");
    let mut scope = episode::explicit(&label)?;
    if let Some(raw) = season {
        scope = episode::merge(scope, (Some(positive(raw)?), None))?;
    }
    if let Some(raw) = episode {
        scope = episode::merge(scope, (None, Some(positive(raw)?)))?;
    }
    if let Some(number) = nested.and_then(positive) {
        scope = episode::merge(scope, (None, Some(number)))?;
    }
    Some((scope.0.unwrap_or(1), scope.1?))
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
    let mut candidates = Vec::new();
    let mut owners = BTreeMap::new();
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
    let locked = ":is([data-protected],[data-locked],[data-premium],[data-drm],[data-license],.locked,.premium,[aria-disabled=true])";
    let selector = format!(
        ":is({matchers}):not([hidden],[disabled],[onclick],[data-headers],[data-cookie],[data-token],[data-encrypted],[data-referer]):not({locked}):not({locked} *)"
    );
    for row in rows(
        body,
        &selector,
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
            let Some(pair) = coordinates(field(&row, 2), field(&row, 3), field(&row, 4), label)
            else {
                continue;
            };
            pair
        };
        let Some(url) = field(&row, 0).or_else(|| field(&row, 1)) else {
            continue;
        };
        let Some(track) = video(url, label) else {
            continue;
        };
        let Some(file) = track.url.as_deref() else {
            continue;
        };
        let Some(evidence) = episode::explicit(episode::filename(file)) else {
            continue;
        };
        if (film && evidence != (None, None))
            || (!film && episode::merge((Some(pair.0), Some(pair.1)), evidence).is_none())
        {
            continue;
        }
        // Check all visible episodes before projecting the selected one.
        // Drop reused files before they can displace a good same-host backup.
        let owner = (pair, track.edition.clone());
        let slot = owners
            .entry(file.to_owned())
            .or_insert_with(|| Some(owner.clone()));
        if slot.as_ref() != Some(&owner) {
            *slot = None;
        }
        if only.is_none_or(|wanted| wanted == pair) {
            candidates.push((pair, track));
        }
    }
    for (pair, track) in candidates {
        if track
            .url
            .as_ref()
            .is_some_and(|url| owners.get(url).is_some_and(Option::is_some))
        {
            index.entry(pair).or_default().add(track)?;
        }
    }
    index.retain(|_, group| group.0.values().any(Option::is_some));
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
        catalog(
            &web::fetch::<Self>(&listing(section, n))?,
            Some((section, n)),
        )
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
        check_page(path, body)?;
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
        check_page(path, html)?;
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
        check_page(path, &html)?;
        let tracks = videos(&html, pair == MOVIE, Some(pair))?
            .remove(&pair)
            .ok_or(Fail::Stale)?;
        for track in tracks.tracks() {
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
        assert_eq!(
            coordinates(None, None, None, "Episódio 12 · 1080p"),
            Some((1, 12))
        );
        assert_eq!(
            coordinates(None, None, None, "Temporada 2 Episódio 3"),
            Some((2, 3))
        );
        assert!(coordinates(Some("2"), Some("3"), None, "Ep. 3 / Ep. 4").is_none());
        assert!(coordinates(Some("2"), Some("3"), None, "S01E03").is_none());
        assert!(coordinates(Some("2"), Some("3"), Some("4"), "Dublado").is_none());
    }

    #[test]
    fn mirror_keys_ignore_control_order_and_query_rotation() {
        let collect = |hosts: &[&str], query: u32| {
            let mut group = Videos::default();
            for host in hosts {
                let url = format!("https://{host}.example.org/rio.mp4?v={query}");
                group
                    .add(video(&url, "Dublado 720p").expect("direct file"))
                    .expect("control");
            }
            group
                .tracks()
                .into_iter()
                .map(|v| v.key)
                .collect::<Vec<_>>()
        };
        let keys = collect(&["one", "two", "one"], 1);
        assert_eq!(keys.len(), 2);
        assert_ne!(keys[0], keys[1]);
        assert_eq!(keys, collect(&["two", "one"], 2));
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
