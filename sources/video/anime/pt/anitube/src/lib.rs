// SPDX-License-Identifier: GPL-3.0-or-later
//! Public AniTube episode pages. Each visible tab owns at most one HLS
//! candidate. Embedded players and proxy pages are not fetched.
use europe_video::{Fail, format_from_url, https, text};
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::playback::Links,
};
use std::collections::{BTreeMap, BTreeSet};

struct Site;
type AniTube = Guest<Hosted<Site>, 5>;
#[path = "../../../../../../templates/regional_genres/reader.rs"]
mod genres;

omnira_source_sdk::export_extended_source!(genres::Grouped<AniTube, 3>);

fn mature(value: &str) -> bool {
    value
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|s| matches!(s, "hentai" | "ecchi" | "adulto" | "xxx"))
}

fn number(label: &str) -> Option<u32> {
    web::ordinal(label, &["episódio", "episodio", "ep", "e"]).or_else(|| label.trim().parse().ok())
}

fn cards(body: &str, selector: &str, heading: Option<&str>) -> Result<BookPage> {
    let mut result = web::empty();
    let mut seen = BTreeSet::new();
    let mut include = heading.is_none();
    let data = rows(
        body,
        selector,
        &[
            ("a", "href"),
            (".aniItemNome, .epiItemNome", ""),
            (".aniItemImg img, .epiItemImg img", "src"),
            (".aniCC, .epiCC", ""),
            ("", "class"),
            ("", ""),
            (".aniItemImg img, .epiItemImg img", "data-src"),
            ("a[href*='/anime/'],a[href*='/video/']", "href"),
        ],
        512,
    )?;
    for row in data {
        if field(&row, 4).is_some_and(|classes| {
            classes
                .split_whitespace()
                .any(|s| s == "aniContainerTitulo")
        }) {
            include = heading
                .is_some_and(|h| field(&row, 5).is_some_and(|s| s.to_lowercase().contains(h)));
            continue;
        }
        let (Some(href), Some(title)) = (field(&row, 7).or_else(|| field(&row, 0)), field(&row, 1))
        else {
            continue;
        };
        if !include || mature(title) || mature(href) {
            continue;
        }
        let Some(mut book) = web::item::<Site>(href, title, field(&row, 6)) else {
            continue;
        };
        if book.cover_url.is_none() {
            book.cover_url =
                web::item::<Site>(href, title, field(&row, 2)).and_then(|b| b.cover_url);
        }
        if field(&row, 3).is_some_and(|s| s.to_lowercase().contains("dublado"))
            && !title.to_lowercase().contains("dublado")
        {
            book.title.push_str(" (Dublado)");
        }
        if seen.insert(book.key.clone()) {
            result.books.push(book);
        }
    }
    Ok(result)
}

fn query(value: &str, page: u32) -> Result<BookPage> {
    let path = if page == 1 {
        String::new()
    } else {
        format!("page/{page}/")
    };
    let html = web::fetch::<Site>(&format!("{}/{path}?s={value}", Site::BASE))?;
    let mut result = cards(&html, ".aniItem, .epiItem", None)?;
    if !result.books.is_empty() && page < 1000 {
        let pager = rows(
            &html,
            "a.next.page-numbers, a[rel=next], .page-numbers.current",
            &[("", "href")],
            32,
        )?;
        let expected = format!("{}/page/{}/?s={value}", Site::BASE, page + 1).replace("%20", "+");
        // Older layouts omit the entire pager. Keep their existing
        // non-empty-page fallback, but honor an explicit final page.
        result.has_next_page = pager.is_empty()
            || pager.iter().any(|row| {
                field(row, 0)
                    .and_then(|href| web::direct_url(Site::BASE, href))
                    .is_some_and(|href| href.replace("%20", "+") == expected)
            });
    }
    Ok(result)
}

fn direct(src: &str) -> Option<String> {
    // A public playlist tab may point directly to HLS or name exactly
    // one playlist in the operator's own video element.
    let raw = src.strip_prefix(Site::BASE).unwrap_or(src);
    let resolved = if let Some(value) = raw.strip_prefix("/videohls.php?d=") {
        if value.contains(['&', '#']) {
            return None;
        }
        web::form_value(value)?
    } else if raw.starts_with('/') && !raw.starts_with("//") {
        format!("{}{raw}", Site::BASE)
    } else {
        src.to_owned()
    };
    https(&resolved)?;
    (format_from_url(&resolved) == Some("hls")).then_some(resolved)
}

fn tab_quality(name: &str) -> Option<u32> {
    media::quality(name).or_else(|| {
        name.split(|c: char| !c.is_ascii_alphanumeric())
            .find_map(|s| match s.to_ascii_uppercase().as_str() {
                "FHD" => Some(1080),
                "HD" => Some(720),
                "SD" => Some(480),
                _ => None,
            })
    })
}

macro_rules! clear {
    ($selector:literal) => {
        concat!(
            $selector,
            ":not([data-drm],[data-license],[data-encrypted],[data-headers],[data-cookie],",
            "[data-token],[data-referer],[data-protected],[data-locked],[data-premium],",
            ".locked,.premium,.trailer)"
        )
    };
}

fn tab_track(url: &str, label: &str, key: &str) -> Option<omnira_source_sdk::content::Track> {
    let mut dubbed = false;
    let mut subbed = false;
    for part in label.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        match part {
            "dublado" | "dublada" => dubbed = true,
            "legendado" | "legendada" => subbed = true,
            "premium" | "trailer" | "preview" | "login" | "locked" | "drm" => return None,
            _ => (),
        }
    }
    let edition = match (dubbed, subbed) {
        (true, true) => return None,
        (true, false) => Some("Dublado"),
        (false, true) => Some("Legendado"),
        (false, false) => None,
    };
    let mut track = media::video(
        url,
        Some("hls"),
        Site::NAME,
        tab_quality(label),
        None,
        dubbed.then_some("pt-BR"),
        key,
    )?;
    track.edition = edition.map(str::to_owned);
    Some(track)
}

impl Web for Site {
    const ID: &'static str = "org.omnira.pt.anitube";
    const KEY: &'static str = "anitube";
    const NAME: &'static str = "AniTube";
    const LANG: &'static str = "pt";
    const BASE: &'static str = "https://www.anitube.news";
    const INFO: &'static str =
        "Animes, séries recentes e episódios em português. Apenas fontes HLS diretas.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Últimos Episódios"),
        ("popular", "Animes Mais Vistos"),
        ("recent", "Animes Recentes"),
        ("acao", "Ação"),
        ("artes-marciais", "Artes Marciais"),
        ("aventura", "Aventura"),
        ("comedia", "Comédia"),
        ("comedia-romantica", "Comédia Romântica"),
        ("drama", "Drama"),
        ("esporte", "Esporte"),
        ("fantasia", "Fantasia"),
        ("ficcao-cientifica", "Ficção Científica"),
        ("jogos", "Jogos"),
        ("magia", "Magia"),
        ("mecha", "Mecha"),
        ("misterio", "Mistério"),
        ("musical", "Musical"),
        ("romance", "Romance"),
        ("seinen", "Seinen"),
        ("shoujo-ai", "Shoujo-ai"),
        ("shounen", "Shounen"),
        ("slice-of-life", "Slice Of Life"),
        ("sobrenatural", "Sobrenatural"),
        ("superpoder", "Superpoder"),
        ("terror", "Terror"),
        ("vida-escolar", "Vida Escolar"),
        ("shoujo", "Shoujo"),
        ("shounen-ai", "Shounen-ai"),
        ("isekai", "Isekai"),
        ("militar", "Militar"),
        ("policial", "Policial"),
        ("psicologico", "Psicológico"),
        ("samurai", "Samurai"),
        ("vampiros", "Vampiros"),
        ("zumbi", "Zumbi"),
        ("historico", "Histórico"),
        ("magica", "Mágica"),
        ("cyberpunk", "Cyberpunk"),
        ("espaco", "Espaço"),
        ("demonios", "Demônios"),
        ("vida-cotidiana", "Vida Cotidiana"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if !matches!(section, "latest" | "popular" | "recent") {
            let term = if section == "demonios" {
                "demônios"
            } else {
                section
            };
            return query(&encode_query_component(&term.replace('-', " ")), page);
        }
        if page != 1 {
            return Ok(web::empty());
        }
        let html = web::fetch::<Self>(&format!("{}/", Self::BASE))?;
        if section == "latest" {
            return cards(&html, ".epiContainer .epiItem", None);
        }
        let (heading, fallback) = if section == "popular" {
            ("animes mais vistos", "#splide01 .splide__slide .aniItem")
        } else {
            ("animes recentes", "#splide02 .splide__slide .aniItem")
        };
        let result = cards(
            &html,
            ".aniContainer .aniContainerTitulo, .aniContainer .aniItem",
            Some(heading),
        )?;
        if result.books.is_empty() {
            cards(&html, fallback, None)
        } else {
            Ok(result)
        }
    }

    fn search(q: &str, page: u32) -> Result<BookPage> {
        let value = encode_query_component(q).replace("%20", "+");
        query(&value, page)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let article = web::route(path)?.trim_end_matches('/');
        if mature(article) || article.contains('.') || article.split('/').count() > 3 {
            return Err(Fail::Permission);
        }
        Ok("anime")
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        for row in rows(body, "link[rel='canonical']", &[("", "href")], 2)? {
            let canonical = field(&row, 0).and_then(web::path::<Self>);
            if canonical.map(|s| s.trim_end_matches('/')) != Some(path.trim_end_matches('/')) {
                return Err(Fail::Stale);
            }
        }
        let mut info = web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("#sinopse2", ""),
                (
                    "#capaAnime img[data-src^='/']:not([data-src^='//'])",
                    "data-src",
                ),
                ("meta[property='og:title']", "content"),
                ("#capaAnime img", "src"),
            ],
            None,
        )?;
        if mature(&info.title) {
            return Err(Fail::Unavailable);
        }
        for row in rows(body, ".boxAnimeSobre .boxAnimeSobreLinha", &[("", "")], 32)? {
            if let Some(voice) = field(&row, 0).and_then(|v| v.strip_prefix("Tipo de Episódio:"))
                && voice.trim().eq_ignore_ascii_case("dublado")
                && !info.title.to_lowercase().contains("dublado")
                && info.title.len() <= 502
            {
                info.title.push_str(" (Dublado)");
            }
            if let Some(genres) = field(&row, 0).and_then(|v| v.strip_prefix("Gênero:")) {
                if mature(genres) {
                    return Err(Fail::Unavailable);
                }
                info.genres = genres
                    .split(',')
                    .filter_map(|s| text(s, 96))
                    .take(32)
                    .map(str::to_owned)
                    .collect();
            }
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        let mut result = vec![];
        if Self::playable(path) {
            if let Some(row) = web::episode::<Self>(path, &info.title, number(&info.title)) {
                result.push(row);
            }
        } else {
            let mut seen = BTreeMap::new();
            for row in rows(
                body,
                clear!(".pagAniListaContainer > a[href]:not([onclick])"),
                &[("", "href"), ("", "")],
                512,
            )? {
                if let (Some(href), Some(label)) = (field(&row, 0), field(&row, 1))
                    && !mature(label)
                    && let Some(ep) = web::episode::<Self>(href, label, number(label))
                {
                    if let Some(previous) = seen.insert(ep.target.clone(), ep.number) {
                        if previous != ep.number {
                            return Err(Fail::Stale);
                        }
                        continue;
                    }
                    result.push(ep);
                }
            }
            result.sort_by_key(|ep| ep.number);
        }
        Ok(result)
    }

    fn playable(path: &str) -> bool {
        let Some(slug) = path.trim_end_matches('/').strip_prefix("video/") else {
            return false;
        };
        !slug.is_empty() && Self::kind(path).is_ok()
    }

    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        let path = web::path::<Self>(page)
            .filter(|value| Self::playable(value))
            .ok_or(Fail::Permission)?;
        Self::details(path, body)?;
        let mut labels = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        for row in rows(
            body,
            clear!("div.pagEpiAbasItem"),
            &[("", "aba-target"), ("", "")],
            64,
        )? {
            let Some(id) = field(&row, 0).filter(|s| media::label(s).is_some()) else {
                continue;
            };
            let Some(name) = field(&row, 1).and_then(|name| text(name, 96)) else {
                continue;
            };
            if labels.insert(id.to_owned(), name.to_owned()).is_some() {
                ambiguous.insert(id.to_owned());
            }
        }
        let mut seen = BTreeSet::new();
        let frames = rows(
            body,
            clear!("div[id]"),
            &[
                ("", "id"),
                (clear!("iframe.metaframe:not([srcdoc])"), "src"),
                (clear!("iframe.metaframe:not([srcdoc])"), "data-src"),
            ],
            512,
        )?;
        // Validate every binding before publishing the first track. Later
        // duplicate containers can invalidate a tab that looked safe earlier.
        let mut tracks = Vec::new();
        for row in frames {
            let Some(key) = field(&row, 0) else { continue };
            let Some(label) = labels.get(key) else {
                continue;
            };
            if !seen.insert(key.to_owned()) {
                ambiguous.insert(key.to_owned());
                continue;
            }
            let src = match field(&row, 1) {
                Some("about:blank") | None => field(&row, 2),
                other => other,
            };
            let Some(url) = src.and_then(direct) else {
                continue;
            };
            if let Some(track) = tab_track(&url, label, key) {
                tracks.push((key.to_owned(), track));
            }
        }
        tracks.retain(|(key, _)| !ambiguous.contains(key));
        // Two tabs naming the same playlist cannot establish two distinct
        // audio cuts. Keep unrelated backups and omit that playlist entirely.
        let mut voices = BTreeMap::new();
        let mut conflicts = BTreeSet::new();
        for (_, track) in &tracks {
            if let Some(url) = &track.url
                && let Some(old) = voices.insert(url.clone(), track.edition.clone())
                && old != track.edition
            {
                conflicts.insert(url.clone());
            }
        }
        let mut published = BTreeSet::new();
        for (_, track) in tracks {
            if let Some(url) = &track.url
                && !conflicts.contains(url)
                && published.insert(url.clone())
            {
                links.add(track)?;
            }
        }
        if published.is_empty() && (!ambiguous.is_empty() || !conflicts.is_empty()) {
            return Err(Fail::Stale);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_proxy_or_untrusted_nested_redirect() {
        let target = "https://media.example.org/v/index.m3u8";
        assert_eq!(direct(target).as_deref(), Some(target));
        assert_eq!(
            direct("/videohls.php?d=https%3A%2F%2Fmedia.example.org%2Fv%2Findex.m3u8").as_deref(),
            Some(target)
        );
        for src in [
            "//media.example.org/movie.m3u8",
            "https://example.org/videohls.php?d=abc",
            "/videohls.php?d=https%3A%2F%2Fmedia.example.org%2Findex.m3u8&x=y",
            "/proxy.php?src=video.m3u8",
            "/videohls.php?d=http%3A%2F%2Fexample.org%2Fx.m3u8",
        ] {
            assert!(direct(src).is_none());
        }
    }

    #[test]
    fn explicit_voice_never_guesses_the_original_language() {
        let url = "https://media.example.org/a.m3u8";
        let dub = tab_track(url, "HD (Dublado)", "one").expect("dubbed playlist");
        let sub = tab_track(url, "FHD | Legendado", "two").expect("subtitled playlist");
        assert_eq!(dub.language.as_deref(), Some("pt-BR"));
        assert_eq!(sub.language, None);
        assert_eq!(sub.edition.as_deref(), Some("Legendado"));
        assert!(tab_track(url, "Dublado / Legendado", "one").is_none());
        assert!(tab_track(url, "Premium HD", "one").is_none());
    }

    #[test]
    fn episode_and_quality_are_explicit() {
        assert!(Site::playable("video/vento-3/"));
        assert!(!Site::playable("anime/vento/"));
        assert_eq!(number("Vento – Episódio 3"), Some(3));
        assert_eq!(tab_quality("FHD"), Some(1080));
        assert_eq!(tab_quality("Alternativo"), None);
    }
}
