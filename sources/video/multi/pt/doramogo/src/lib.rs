// SPDX-License-Identifier: GPL-3.0-or-later
//! Direct public playlist branch only. Never guess a proxy, substitute a
//! missing season or probe stream URLs during catalog operations.
use europe_video::{Fail, https};
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::playback::Links,
};
use std::collections::BTreeSet;

struct Site;
type Doramogo = Guest<Hosted<Site>, 4>;
omnira_source_sdk::export_extended_source!(Doramogo);

#[derive(PartialEq, Eq, Debug)]
enum Entry<'a> {
    Film(&'a str),
    Series(&'a str),
    Episode(&'a str, u32, u32),
}

fn n(raw: &str) -> Option<u32> {
    if !raw.bytes().all(|v| v.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|n| (1..=999_999).contains(n))
}

fn entry(path: &str) -> Option<Entry<'_>> {
    let mut fields = web::route(path).ok()?.trim_end_matches('/').split('/');
    let kind = fields.next()?;
    let slug = fields
        .next()
        .filter(|s| !s.contains('.') && s.starts_with(|c: char| c.is_ascii_alphanumeric()))?;
    match (kind, fields.next(), fields.next(), fields.next()) {
        ("filmes", None, None, None) => Some(Entry::Film(slug)),
        ("series", None, None, None) => Some(Entry::Series(slug)),
        ("series", Some(s), Some(e), None) => {
            let season = n(s
                .strip_prefix("temporada-")
                .or_else(|| s.strip_prefix("temporada_"))?)?;
            let ep = n(e
                .strip_prefix("episodio-")
                .or_else(|| e.strip_prefix("ep-"))
                .or_else(|| e.strip_prefix("ep"))?)?;
            Some(Entry::Episode(slug, season, ep))
        }
        _ => None,
    }
}

fn suffix(path: &str) -> Result<String> {
    let (slug, tail) = match entry(path) {
        Some(Entry::Film(slug)) => (slug, "stream".to_owned()),
        Some(Entry::Episode(slug, season, episode)) => {
            (slug, format!("{season:02}-temporada/{episode:02}"))
        }
        _ => return Err(Fail::Permission),
    };
    Ok(format!(
        "/{}/{slug}/{tail}/stream.m3u8",
        slug[..1].to_ascii_uppercase()
    ))
}

fn playlists<'a>(html: &'a str, suffix: &str) -> Result<Vec<&'a str>> {
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for script in html.split("<script").skip(1).take(128) {
        let Some((_, body)) = script.split_once('>') else {
            continue;
        };
        let Some((body, _)) = body.split_once("</script>") else {
            continue;
        };
        if body.len() > 128 * 1024 || !body.contains("stream.m3u8") {
            continue;
        }
        let lower = body.to_ascii_lowercase();
        if ["widevine", "licenseurl", "drm", "encrypted", "trailer"]
            .iter()
            .any(|flag| lower.contains(flag))
        {
            continue;
        }
        for raw in body.split(['"', '\'']) {
            let path = raw.split('?').next().unwrap_or_default();
            if (path == suffix || (path.ends_with(suffix) && https(raw).is_some()))
                && seen.insert(path)
            {
                result.push(raw);
                if result.len() > 8 {
                    return Err(Fail::InvalidResponse);
                }
            }
        }
    }
    Ok(result)
}

fn listing(section: &str, n: u32) -> String {
    let path = match section {
        "latest" if n == 1 => "episodios".to_owned(),
        "latest" => format!("episodios?pagina={n}"),
        "dub" | "sub" => {
            let lang = if section == "dub" { "DUB" } else { "LEG" };
            let mut value =
                format!("dorama?slug=&status=&ano=&classificacao_idade=&idiomar={lang}");
            if n > 1 {
                value.push_str(&format!("&pagina={n}"));
            }
            value
        }
        "films" if n == 1 => "filmes".to_owned(),
        "films" => format!("filmes?pagina={n}"),
        _ if n == 1 => format!("genero/dorama-{section}"),
        _ => format!("genero/dorama-{section}/pagina/{n}"),
    };
    format!("{}/{path}", Site::BASE)
}

fn search_url(query: &str, n: u32) -> Result<String> {
    let term = encode_query_component(query).replace("%20", "+");
    let url = if n == 1 {
        format!("{}/search/?q={term}", Site::BASE)
    } else {
        if term.to_ascii_lowercase().contains("%2f") || matches!(term.as_str(), "." | "..") {
            return Err(Fail::Permission);
        }
        format!("{}/search/{term}/pagina/{n}", Site::BASE)
    };
    Ok(url)
}

fn check_page(path: &str, html: &str) -> Result<()> {
    for row in rows(html, "link[rel=canonical]", &[("", "href")], 2)? {
        let target = field(&row, 0).and_then(web::path::<Site>);
        if target.map(|p| p.trim_end_matches('/')) != Some(path.trim_end_matches('/')) {
            return Err(Fail::Stale);
        }
    }
    Ok(())
}

fn cards(url: &str, search: bool, next: Option<&str>) -> Result<BookPage> {
    let body = web::fetch::<Site>(url)?;
    let more = if let Some(expected) = next {
        rows(
            &body,
            "a[href*='/pagina/'],a[href*='pagina=']",
            &[("", "href")],
            64,
        )?
        .iter()
        .any(|row| {
            field(row, 0)
                .and_then(|href| web::direct_url(url, href))
                .is_some_and(|v| v.trim_end_matches('/').replace("%20", "+") == expected)
        })
    } else {
        false
    };
    let selector = if search {
        ".doramogo-search-result-card"
    } else {
        ".episode-card"
    };
    let mut result = web::empty();
    let mut seen = BTreeSet::new();
    for row in rows(
        &body,
        selector,
        &[
            ("a[href^='/series/'], a[href^='/filmes/']", "href"),
            ("#doramogo-search-result-title a, h3", ""),
            ("img", "data-src"),
            ("a", "href"),
            ("a", "title"),
            ("img", "src"),
            ("img", "alt"),
        ],
        256,
    )? {
        let Some(href) = field(&row, 0).or_else(|| field(&row, 3)) else {
            continue;
        };
        let Some(title) = field(&row, 1)
            .or_else(|| field(&row, 4))
            .or_else(|| field(&row, 6))
        else {
            continue;
        };
        let Some(mut item) =
            web::item::<Site>(href, title, field(&row, 2).or_else(|| field(&row, 5)))
        else {
            continue;
        };
        if let Some(Entry::Episode(_, s, ep)) = web::path::<Site>(href).and_then(entry) {
            item.title.push_str(&format!(" · T{s} E{ep}"));
        }
        if seen.insert(item.key.clone()) {
            result.books.push(item);
        }
    }
    result.has_next_page = more && !result.books.is_empty();
    Ok(result)
}

impl Web for Site {
    const ID: &'static str = "org.omnira.pt.doramogo";
    const KEY: &'static str = "doramogo";
    const NAME: &'static str = "Doramogo";
    const LANG: &'static str = "pt";
    const BASE: &'static str = "https://www.doramogo.net";
    const INFO: &'static str =
        "Doramas por gênero e idioma. Filmes e episódios com playlists públicas identificadas.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Episódios Recentes"),
        ("dub", "Doramas Dublados"),
        ("sub", "Doramas Legendados"),
        ("acao", "Ação"),
        ("aventura", "Aventura"),
        ("comedia", "Comédia"),
        ("crime", "Crime"),
        ("drama", "Drama"),
        ("familia", "Família"),
        ("fantasia", "Fantasia"),
        ("ficcao-cientifica", "Ficção Científica"),
        ("misterio", "Mistério"),
        ("reality", "Reality Shows"),
        ("sci-fi", "Sci-Fi"),
        ("films", "Filmes"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let url = listing(section, n);
        let next = (n < 1000).then(|| listing(section, n + 1));
        cards(&url, false, next.as_deref())
    }
    fn search(query: &str, n: u32) -> Result<BookPage> {
        let url = search_url(query, n)?;
        let next = if n < 1000 {
            search_url(query, n + 1).ok()
        } else {
            None
        };
        cards(&url, true, next.as_deref())
    }

    fn kind(path: &str) -> Result<&'static str> {
        match entry(path) {
            Some(Entry::Film(_)) => Ok("movie"),
            Some(_) => Ok("series"),
            None => Err(Fail::Permission),
        }
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        check_page(path, html)?;
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("#sinopse-text, #synopsis p, .synopsis-text", ""),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                ("#w-55", "src"),
            ],
            Some(".gens a"),
        )
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let series = match entry(path) {
            Some(Entry::Film(_)) => {
                return web::film::<Self>(path, &Self::details(path, body)?.title);
            }
            Some(Entry::Episode(_, season, number)) => {
                return Ok(vec![part(
                    path,
                    &Self::details(path, body)?.title,
                    season,
                    number,
                )?]);
            }
            Some(Entry::Series(slug)) => slug,
            None => return Err(Fail::Permission),
        };
        check_page(path, body)?;
        let mut result = Vec::new();
        let mut seen = BTreeSet::new();
        for row in rows(
            body,
            concat!(
                ".dorama-one-episode-item[href]:not([hidden],[disabled],[onclick],[aria-disabled=true])",
                ":not(:is(.locked,.premium,[data-locked],[data-premium],[data-protected]))",
                ":not(:is(.locked,.premium,[data-locked],[data-premium],[data-protected]) *)"
            ),
            &[
                ("", "href"),
                (".episode-title", ""),
                (".dorama-one-episode-number", ""),
            ],
            512,
        )? {
            let Some(path) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some(Entry::Episode(slug, season, number)) = entry(path) else {
                continue;
            };
            if slug != series
                || field(&row, 2)
                    .and_then(n)
                    .is_some_and(|display| display != number)
                || !seen.insert((season, number))
            {
                continue;
            }
            result.push(part(
                path,
                field(&row, 1).unwrap_or_default(),
                season,
                number,
            )?);
        }
        Ok(result)
    }

    fn playable(path: &str) -> bool {
        matches!(entry(path), Some(Entry::Film(_) | Entry::Episode(..)))
    }

    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        let path = web::path::<Self>(page).ok_or(Fail::Permission)?;
        check_page(path, body)?;
        let headings = rows(body, "h1", &[("", "")], 2)?;
        let heading = headings
            .first()
            .and_then(|row| field(row, 0))
            .unwrap_or_default()
            .to_lowercase();
        if let Some(Entry::Episode(_, _, expected)) = entry(path)
            && web::ordinal(&heading, &["episódio", "episodio", "ep"])
                .is_some_and(|v| v != expected)
        {
            return Err(Fail::Stale);
        }
        let words = heading.split(|c: char| !c.is_alphanumeric());
        let dubbed = words.clone().any(|s| matches!(s, "dublado" | "dublada"));
        let subbed = words
            .clone()
            .any(|s| matches!(s, "legendado" | "legendada"));
        let mut players = BTreeSet::new();
        for url in playlists(body, &suffix(path)?)? {
            let local;
            let url = if url.starts_with('/') {
                local = format!("{}{url}", Self::BASE);
                local.as_str()
            } else {
                url
            };
            let Some(host) = url
                .strip_prefix("https://")
                .and_then(|s| s.split_once('/'))
                .map(|pair| pair.0)
            else {
                continue;
            };
            let id = host.replace('.', "_");
            if media::label(&id).is_some()
                && players.insert(id.clone())
                && let Some(mut video) =
                    media::video(url, Some("hls"), Self::NAME, None, None, None, &id)
            {
                match (dubbed, subbed) {
                    (true, false) => {
                        video.edition = Some("Dublado".into());
                        video.language = Some("pt-BR".into());
                    }
                    (false, true) => video.edition = Some("Legendado".into()),
                    _ => (),
                }
                links.add(video)?;
            }
        }
        Ok(())
    }
}

fn part(path: &str, title: &str, season: u32, number: u32) -> Result<Episode> {
    let fallback;
    let title = if title.is_empty() {
        fallback = format!("Episódio {number}");
        fallback.as_str()
    } else {
        title
    };
    let mut result =
        web::episode::<Site>(path, title, Some(number)).ok_or(Fail::InvalidResponse)?;
    result.season = Some((season, format!("Temporada {season}")));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_requires_real_series_and_both_numbers() {
        assert_eq!(
            suffix("series/vento/temporada-2/episodio-3").expect("season and episode playlist"),
            "/V/vento/02-temporada/03/stream.m3u8"
        );
        assert_eq!(
            suffix("filmes/vento/").expect("film playlist"),
            "/V/vento/stream/stream.m3u8"
        );
        for invalid in [
            "series/vento",
            "series/vento/episodio-3",
            "series/vento/temporada-2/episodio-0",
            "series/vento/temporada-2/episodio-3/promo",
            "filmes/vento?clip=trailer",
        ] {
            assert!(suffix(invalid).is_err());
        }
    }

    #[test]
    fn selected_path_only_no_protected_or_duplicate_query_variants() {
        let data = r#"<script>file:'https://invalid.example.org/V/vento/01-temporada/03/stream.m3u8'</script>
            <script>drm: true, file:'https://protected.example.org/V/vento/02-temporada/03/stream.m3u8'</script>
            <script>file:"https://media.example.org/V/vento/02-temporada/03/stream.m3u8?nocache=7";
            file2:"https://media.example.org/V/vento/02-temporada/03/stream.m3u8?nocache=8";</script>"#;
        let valid = playlists(data, "/V/vento/02-temporada/03/stream.m3u8")
            .expect("clear playlist for the selected episode");
        assert_eq!(
            valid,
            ["https://media.example.org/V/vento/02-temporada/03/stream.m3u8?nocache=7"]
        );
    }
}
