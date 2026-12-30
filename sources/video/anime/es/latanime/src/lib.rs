// SPDX-License-Identifier: Apache-2.0
//! Public-page implementation for the Latin American and Castilian filters.
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use film_controls::frames::Frames;
use omnira_regional_video::{
    Guest, media, routing,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hasher},
};

struct Registration;

fn excluded(raw: &str) -> bool {
    raw.contains("18+")
        || raw
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| {
                matches!(
                    word,
                    "adult"
                        | "adultos"
                        | "hentai"
                        | "ecchi"
                        | "nsfw"
                        | "xxx"
                        | "trailer"
                        | "tráiler"
                        | "teaser"
                        | "preview"
                        | "premium"
                        | "drm"
                )
            })
}

fn part(path: &str) -> Option<(&str, u32)> {
    let value = path.strip_prefix("ver/")?.trim_end_matches('/');
    let (slug, raw) = value.rsplit_once("-episodio-")?;
    if slug.is_empty()
        || slug.contains('/')
        || excluded(slug)
        || raw.len() > 6
        || !raw.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((slug, raw.parse().ok().filter(|&n| n > 0)?))
}

fn work(href: &str) -> Option<String> {
    let path = web::path::<Registration>(href)?;
    let slug = if let Some((slug, _)) = part(path) {
        slug
    } else if let Some(media) = path.strip_prefix("media/") {
        media.split('/').next()?
    } else {
        path.strip_prefix("anime/")?.trim_end_matches('/')
    };
    if slug.is_empty() || slug.contains('/') || excluded(slug) {
        return None;
    }
    Some(format!("anime/{slug}"))
}

fn cards(base: &str, n: u32) -> Result<BookPage> {
    let url = if n > 1 {
        web::query(base, "p", &n.to_string())?
    } else {
        base.to_owned()
    };
    let html = web::fetch::<Registration>(&url)?;
    let mut page = web::empty();
    let mut positions = BTreeMap::<String, usize>::new();
    for row in web::rows(
        &html,
        "div.col-6, div.col-md-6, div.col-md-4, div.item, article[class~='group/item']",
        &[
            ("a", "href"),
            ("h2, h3, span.title, div.text-2xs", ""),
            ("img", "data-src"),
            ("img", "src"),
            ("", ""),
        ],
        512,
    )? {
        let Some(path) = web::field(&row, 0).and_then(work) else {
            continue;
        };
        let Some(title) = web::field(&row, 1) else {
            continue;
        };
        if excluded(title) || web::field(&row, 4).is_some_and(excluded) {
            continue;
        }
        let Some(mut book) = web::item::<Registration>(&path, title, web::field(&row, 2)) else {
            continue;
        };
        if book.cover_url.is_none() {
            book.cover_url = web::item::<Registration>(&path, title, web::field(&row, 3))
                .and_then(|b| b.cover_url);
        }
        // Episode and series cards share a work. Preserve the result order
        // while filling missing artwork from a later card for that work.
        if let Some(&i) = positions.get(&book.key) {
            if page.books[i].cover_url.is_none() {
                page.books[i].cover_url = book.cover_url;
            }
        } else {
            positions.insert(book.key.clone(), page.books.len());
            page.books.push(book);
        }
    }
    // A sidebar or a second search may have its own pagination.
    if !page.books.is_empty() && n < 1000 {
        let next = n + 1;
        let expected = web::query(base, "p", &next.to_string())?;
        page.has_next_page = web::rows(
            &html,
            &format!("a[rel=next], a[href$='?p={next}'], a[href$='&p={next}']"),
            &[("", "href")],
            16,
        )?
        .iter()
        .any(|row| {
            web::field(row, 0)
                .and_then(|v| web::direct_url(&url, v))
                .is_some_and(|href| href.replace("%20", "+") == expected)
        });
    }
    Ok(page)
}

fn language(label: &str) -> Option<&'static str> {
    let text = label.to_ascii_lowercase();
    let words = text.split(|c: char| !c.is_ascii_alphabetic());
    if words
        .clone()
        .any(|w| matches!(w, "sub" | "subtitulado" | "dual"))
    {
        return None;
    }
    match (
        words.clone().any(|w| w == "latino"),
        words.clone().any(|w| w == "castellano"),
    ) {
        (true, false) => Some("es-419"),
        (false, true) => Some("es-ES"),
        _ => None,
    }
}

impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.es.latanime";
    const KEY: &'static str = "latanime";
    const NAME: &'static str = "Latanime";
    const LANG: &'static str = "es";
    const BASE: &'static str = "https://latanime.org";
    const INFO: &'static str = "Busca anime y elige capítulos con archivos de vídeo directos. Los reproductores externos requieren una integración propia.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Añadidos recientemente"),
        ("animes", "Últimos animes"),
        ("latino", "Latino"),
        ("castellano", "Castellano"),
        ("emision", "En emisión"),
        ("aventura", "Aventura"),
        ("ciencia-ficcion", "Ciencia ficción"),
        ("comedia", "Comedia"),
        ("deportes", "Deportes"),
        ("drama", "Drama"),
        ("escolares", "Escolares"),
        ("fantasia", "Fantasía"),
        ("horror", "Horror"),
        ("josei", "Josei"),
        ("magia", "Magia"),
        ("mecha", "Mecha"),
        ("militar", "Militar"),
        ("misterio", "Misterio"),
        ("parodias", "Parodias"),
        ("psicologico", "Psicológico"),
        ("recuerdos-de-la-vida", "Recuerdos de la vida"),
        ("seinen", "Seinen"),
        ("shojo", "Shojo"),
        ("shonen", "Shonen"),
        ("sobrenatural", "Sobrenatural"),
        ("vampiros", "Vampiros"),
        ("espacial", "Espacial"),
        ("historico", "Histórico"),
        ("samurai", "Samurai"),
        ("artes-marciales", "Artes marciales"),
        ("demonios", "Demonios"),
        ("romance", "Romance"),
        ("dementia", "Dementia"),
        ("policia", "Policía"),
        ("donghua", "Donghua"),
        ("suspenso", "Suspenso"),
        ("isekai", "Isekai"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let url = match section {
            "latest" => format!("{}/", Self::BASE),
            "animes" => format!("{}/animes", Self::BASE),
            "emision" => format!("{}/emision", Self::BASE),
            _ => format!(
                "{}/animes?fecha=false&genero={section}&letra=false&categoria=false",
                Self::BASE
            ),
        };
        cards(&url, n)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if excluded(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/buscar", Self::BASE), "q", query)?;
        cards(&url, n)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if let Some(id) = path.strip_prefix("anime/")
            && !id.is_empty()
            && !id.contains('/')
            && !excluded(id)
        {
            Ok("anime")
        } else {
            Err(Failure::InvalidResponse)
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("div.col-lg-9 h2", ""),
                ("div.col-lg-9 p.opacity-75", ""),
                (
                    "div.serieimgficha img[data-src^='/']:not([data-src^='//'])",
                    "data-src",
                ),
                ("h2", ""),
                ("div.serieimgficha img", "src"),
            ],
            Some("div.col-lg-9 a div.btn"),
        )?;
        if excluded(&info.title) || info.genres.iter().any(|v| excluded(v)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        Self::details(path, html)?;
        let mut episodes = BTreeMap::new();
        let mut links = web::rows(
            html,
            "div[style*='overflow-y: auto'] > a[href], div[style*='overflow-y:auto'] > a[href]",
            &[("", "href"), ("", "")],
            512,
        )?;
        if links.is_empty() {
            links = web::rows(
                html,
                "div.row div a[href*='/ver/']",
                &[("", "href"), (".cap-layout", "")],
                512,
            )?;
        }
        for row in links {
            let (Some(href), Some(label)) = (web::field(&row, 0), web::field(&row, 1)) else {
                continue;
            };
            let Some((slug, n)) = web::path::<Self>(href).and_then(part) else {
                continue;
            };
            if path.strip_prefix("anime/") != Some(slug)
                || excluded(label)
                || web::ordinal(label, &["Capitulo", "Capítulo", "Episodio"])
                    .is_some_and(|m| m != n)
            {
                continue;
            }
            if let Some(ep) = web::episode::<Self>(href, label, Some(n))
                && let Some(item) = episodes.insert(n, ep)
                && Some(item.target.as_str()) != web::path::<Self>(href)
            {
                return Err(Failure::Stale);
            }
        }
        Ok(episodes.into_values().collect())
    }

    fn playable(target: &str) -> bool {
        part(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "anime" || !Self::playable(target) {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{target}", Self::BASE);
        let html = web::fetch::<Self>(&page)?;
        let mut frames = Frames::default();
        let mut tracks = Vec::new();
        let mut seen = BTreeSet::new();
        // Only a plain public embed URL carried by the selected control.
        // No player scripts, redirected destinations or file-site URL rewrites.
        let open =
            ":not([data-premium],[data-locked],[data-protected],[data-token],.premium,.locked)";
        let buttons = format!(
            ":is(ul.cap_repro li, li#play-video) a[data-player]{0}{open}",
            film_controls::PASSIVE
        );
        for row in web::rows(&html, &buttons, &[("", "data-player"), ("", "")], 64)? {
            let Some(word) = web::field(&row, 0).filter(|v| v.len() <= 1024) else {
                continue;
            };
            let hint = web::field(&row, 1).unwrap_or("");
            if excluded(hint) {
                continue;
            }
            let Ok(bytes) = STANDARD
                .decode(word)
                .or_else(|_| STANDARD_NO_PAD.decode(word))
            else {
                continue;
            };
            if let Ok(url) = std::str::from_utf8(&bytes)
                && !excluded(url)
                && !url.contains(['?', '#', '%', '\\'])
            {
                frames.push(url, hint, "anime");
            }
        }
        let selector = concat!(
            "div.descarga2 div a[href]:not([data-player]):not([onclick]):not([hidden])",
            ":not([data-key]):not([data-referer]):not([data-cookie]):not([data-headers])",
            ":not([data-drm]):not([data-encrypted]):not([data-license])"
        );
        for row in web::rows(
            &html,
            &format!("{selector}{open}:not([aria-disabled=true],[rel=sponsored])"),
            &[
                ("", "href"),
                ("", ""),
                ("", "type"),
                ("", "hreflang"),
                ("", "srclang"),
                ("", "data-quality"),
            ],
            64,
        )? {
            let Some(raw) = web::field(&row, 0) else {
                continue;
            };
            let label = web::field(&row, 1).unwrap_or_default();
            if raw.contains(['?', '#', '%', '\\'])
                || raw.starts_with("//")
                || excluded(raw)
                || excluded(label)
                || raw.contains("pixeldrain.com")
                || raw.split('/').any(|v| matches!(v, ".." | "."))
            {
                continue;
            }
            let Some(url) = web::direct_url(&page, raw) else {
                continue;
            };
            let mut hash = DefaultHasher::new();
            hash.write(url.as_bytes());
            let id = format!("{:x}", hash.finish());
            let mime = web::field(&row, 2);
            if let Some(language) = web::field(&row, 3).or_else(|| web::field(&row, 4))
                && let Some(mut subtitle) = media::caption(&url, language, mime)
            {
                subtitle.key.push_str(&format!(":{id}"));
                if seen.insert(subtitle.key.clone()) {
                    tracks.push(subtitle);
                }
            } else if let Some(video) = media::video(
                &url,
                mime,
                Self::NAME,
                media::quality(label).or_else(|| web::field(&row, 5).and_then(media::quality)),
                None,
                language(label),
                &id,
            ) {
                if seen.insert(video.key.clone()) {
                    tracks.push(video);
                }
            } else {
                frames.push(&url, label, "anime");
            }
        }
        tracks.extend(frames.into_tracks());
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_only_preserve_the_identified_series() {
        assert_eq!(
            work("/ver/quiet-river-episodio-3").as_deref(),
            Some("anime/quiet-river")
        );
        assert_eq!(
            work("/media/quiet-river/4").as_deref(),
            Some("anime/quiet-river")
        );
        assert!(work("/ver/quiet-river-episodio-3-4").is_none());
        assert!(work("https://outside.example.org/anime/quiet-river").is_none());
        assert_eq!(language("Latino 1080p"), Some("es-419"));
        assert_eq!(language("Castellano 720p"), Some("es-ES"));
        assert_eq!(language("Dual Latino Castellano"), None);
    }
}

#[path = "../../../../../../templates/regional_genres/reader.rs"]
mod genres;

type Catalog = Guest<Hosted<Registration>, 5>;
omnira_source_sdk::export_extended_source!(genres::Grouped<Catalog, 5>);
