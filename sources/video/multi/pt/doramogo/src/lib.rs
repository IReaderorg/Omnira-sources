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
type Doramogo = Guest<Hosted<Site>, 2>;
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
            if path.ends_with(suffix) && https(raw).is_some() && seen.insert(path) {
                result.push(raw);
                if result.len() > 8 {
                    return Err(Fail::InvalidResponse);
                }
            }
        }
    }
    Ok(result)
}

fn cards(url: &str, search: bool, n: u32) -> Result<BookPage> {
    let body = web::fetch::<Site>(url)?;
    let next = n + 1;
    let nav =
        format!("a[href*='/pagina/{next}'], a[href*='pagina={next}'], a[href*='page={next}']");
    let more = !rows(&body, &nav, &[("", "href")], 64)?.is_empty();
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
            "films" => return Ok(web::empty()),
            _ if n == 1 => format!("genero/dorama-{section}"),
            _ => format!("genero/dorama-{section}/pagina/{n}"),
        };
        let mut page = cards(&format!("{}/{path}", Self::BASE), false, n)?;
        if section == "films" {
            page.has_next_page = false;
        }
        Ok(page)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        let term = encode_query_component(query).replace("%20", "+");
        let url = if n == 1 {
            format!("{}/search/?q={term}", Self::BASE)
        } else {
            if term.to_ascii_lowercase().contains("%2f") || matches!(term.as_str(), "." | "..") {
                return Err(Fail::Permission);
            }
            format!("{}/search/{term}/pagina/{n}", Self::BASE)
        };
        cards(&url, true, n)
    }

    fn kind(path: &str) -> Result<&'static str> {
        match entry(path) {
            Some(Entry::Film(_)) => Ok("movie"),
            Some(_) => Ok("series"),
            None => Err(Fail::Permission),
        }
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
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
        let mut result = Vec::new();
        let mut seen = BTreeSet::new();
        for row in rows(
            body,
            ".dorama-one-episode-item[href]",
            &[("", "href"), (".episode-title", "")],
            512,
        )? {
            let Some(path) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some(Entry::Episode(slug, season, number)) = entry(path) else {
                continue;
            };
            if slug != series || !seen.insert((season, number)) {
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
        let mut players = BTreeSet::new();
        for url in playlists(body, &suffix(path)?)? {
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
                && let Some(video) =
                    media::video(url, Some("hls"), Self::NAME, None, None, None, &id)
            {
                links.add(video)?;
            }
        }
        Ok(())
    }
}

fn part(path: &str, title: &str, season: u32, number: u32) -> Result<Episode> {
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
