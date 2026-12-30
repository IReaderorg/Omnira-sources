//! Apache-2.0. Keiyoushi extensions-source@79b9d048914d src/es/lectortmounoriginal.
//! Public archive form and reader only. No accounts, redirects or stored nonces.
use mihon_madara::*;
use serde_json::Value;
use std::collections::BTreeSet;

struct Lector;

impl Profile for Lector {
    const VERSION: u32 = 1;
    type Family = Self;
    const SITE: Site = Site {
        id: "org.omnira.es.lectortmounoriginal",
        name: "LectorTMO (unoriginal)",
        language: "es",
        origin: "https://lectortmo.vip",
        base: "https://lectortmo.vip",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self {
        Self
    }
}

fn route(site: &Site, key: &str, prefix: &str) -> ResultOf<()> {
    let id = site.path(key)?.strip_prefix(prefix).ok_or(DENIED)?;
    slug(id).map_err(|_| DENIED)?;
    Ok(())
}

// Read the same anonymous form field the public archive submits. Never evaluate scripts.
fn archive_nonce(body: &str) -> ResultOf<&str> {
    body.split("<script")
        .skip(1)
        .filter_map(|s| s.split_once("</script>").map(|p| p.0))
        .filter_map(|s| s.split_once("MnArchive"))
        .filter_map(|(_, s)| s.split_once("nonce:"))
        .filter_map(|(_, s)| {
            s.trim_start()
                .strip_prefix('"')?
                .split_once('"')
                .map(|p| p.0)
        })
        .find(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .ok_or_else(|| INVALID.into())
}

// Keep form values separate from the labels displayed by the Spanish UI.
const ORDER: Select<'static> = Select {
    id: "orderby",
    label: "Ordenar por",
    options: &[
        ("Más Vistos", "views"),
        ("Más Recientes", "date"),
        ("A – Z", "title"),
        ("Z – A", "title-desc"),
    ],
};
const KIND: Select<'static> = Select {
    id: "media_type",
    label: "Tipo",
    options: &[
        ("Todos", ""),
        ("Manga", "manga"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
        ("Oel", "oel"),
        ("One Shot", "one-shot"),
    ],
};
const AUDIENCE: Select<'static> = Select {
    id: "demographic",
    label: "Demografía",
    options: &[
        ("Todas", ""),
        ("Shounen", "Shounen"),
        ("Shoujo", "Shoujo"),
        ("Seinen", "Seinen"),
        ("Josei", "Josei"),
        ("Kids", "Kids"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Estado",
    options: &[
        ("Todos", ""),
        ("En emisión", "currently publishing"),
        ("Finalizado", "finished"),
        ("En pausa", "on hiatus"),
        ("No publicado", "not yet published"),
        ("Descontinuado", "discontinued"),
    ],
};

// Draft builds used text controls. Keep their previously saved values usable.
fn option(filter: Select<'static>, fields: &[FilterValue]) -> ResultOf<&'static str> {
    let raw = field(fields, filter.id);
    if raw.is_empty() {
        return Ok(filter.options[0].1);
    }
    filter
        .options
        .iter()
        .find(|(label, value)| raw == *label || raw == *value)
        .map(|(_, v)| *v)
        .ok_or_else(|| INVALID.into())
}

fn catalog_form(
    nonce: &str,
    listing: &str,
    page: u32,
    query: &str,
    filters: &[FilterValue],
) -> ResultOf<String> {
    let mut f = Form::default();
    f.add("action", "mn_archive_filter");
    f.add("nonce", nonce);
    f.add("paged", &page.to_string());
    if !listing.is_empty() {
        f.add(
            "orderby",
            if listing == "latest" { "date" } else { "views" },
        );
    } else {
        f.add("search", query);
        f.add("orderby", option(ORDER, filters)?);
        f.add("media_type", option(KIND, filters)?);
        f.add("genre", field(filters, "genre"));
        f.add("demographic", option(AUDIENCE, filters)?);
        f.add("status", option(STATUS, filters)?);
    }
    Ok(f.body())
}

impl Reader for Lector {
    fn direct_directory(&self) -> Option<&'static str> {
        Some("manga")
    }
    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        vec![
            ORDER.definition(),
            KIND.definition(),
            input("genre", "Género"),
            AUDIENCE.definition(),
            STATUS.definition(),
        ]
    }

    fn browse(
        &self,
        s: &Site,
        listing: &str,
        page: u32,
        q: &str,
        f: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let archive = format!("{}/manga/", s.base);
        let response = s.request(HostHttpRequest::get(&archive))?;
        document(&response.body)?;
        let body = catalog_form(archive_nonce(&response.body)?, listing, page, q, f)?;
        let response = s.request(post(&format!("{}/wp-admin/admin-ajax.php", s.base), &body))?;
        let data: Value = serde_json::from_str(&response.body).map_err(|_| INVALID)?;
        if data["success"] == false {
            return Err(INVALID.into());
        }
        let doc = document(data["data"]["html"].as_str().ok_or(INVALID)?)?;
        let mut books = vec![];
        let mut seen = BTreeSet::new();
        for card in doc.select("div.manga-card-wrapper > a.block")? {
            let url = absolute(&archive, &card.attr("href").ok_or(INVALID)?)?;
            route(s, &url, "manga/")?;
            let key = s.url(s.path(&url)?, true)?;
            if seen.insert(key.clone()) {
                books.push(BookItem {
                    key,
                    title: text(&card, "h3.manga-title")?.ok_or(INVALID)?,
                    author: None,
                    cover_url: cover(s, &card, ".manga-cover-wrap img", &archive)?,
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("#manga-pagination a.next")?.is_some(),
        })
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        route(s, key, "manga/")?;
        let doc = s.get(key)?;
        let mut status = None;
        let mut genres = vec![];
        for badge in values(&doc, "main div:has(> h1) > div:first-child > span")? {
            if matches!(
                badge.to_lowercase().as_str(),
                "en emisión" | "finalizado" | "en pausa" | "descontinuado" | "no publicado"
            ) {
                status = Some(badge);
            } else {
                genres.push(badge);
            }
        }
        genres.extend(values(&doc, "main a[href*='/manga-genre/']")?);
        let mut synopsis = paragraph(&doc, "main [data-syn-full]")?;
        if synopsis.is_none() {
            for block in doc.select("main section, main div:has(> h2)")? {
                if text(&block, "h2")?.is_some_and(|h| h.contains("Sinopsis")) {
                    synopsis = paragraph(&block, "h2 + div")?;
                    break;
                }
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, "main h1")?.ok_or(INVALID)?,
            cover_url: cover(s, &doc, "main section img", key)?,
            author: None,
            description: synopsis,
            status,
            genres,
        })
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        route(s, key, "manga/")?;
        let doc = s.get(key)?;
        let list = doc.select_first("#mn-chapters-list")?.ok_or(INVALID)?;
        let mut rows = vec![];
        let mut seen = BTreeSet::new();
        for row in list.select("a.chapter-card")? {
            if row.attr("class").is_some_and(|v| {
                v.split_whitespace()
                    .any(|v| matches!(v, "locked" | "premium" | "chapter-locked"))
            }) || row.select_first(".fa-lock, .chapter-locked")?.is_some()
            {
                continue;
            }
            let url = absolute(key, &row.attr("href").ok_or(INVALID)?)?;
            route(s, &url, "manga-chapter/")?;
            let key = s.url(s.path(&url)?, true)?;
            if seen.insert(key.clone()) {
                rows.push(ChapterItem {
                    key,
                    title: text(&row, "span.font-bold")?.ok_or(INVALID)?,
                    date_upload: None,
                    number: None,
                });
            }
        }
        rows.reverse();
        Ok(rows)
    }

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        route(s, key, "manga-chapter/")?;
        let doc = s.get(key)?;
        images(&doc, key, "main#reader-strip img", &["data-src", "src"])
    }
}

omnira_source_sdk::export_extended_source!(Guest<Lector>);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_form_preserves_legacy_values() {
        let filters = |value: &str| {
            [FilterValue {
                id: "status".into(),
                value: value.into(),
            }]
        };
        let body =
            catalog_form("sample", "", 1, "", &filters("En emisión")).expect("Spanish option");
        assert!(body.ends_with("status=currently%20publishing"));
        assert_eq!(
            catalog_form("sample", "", 1, "", &filters("currently publishing")).as_deref(),
            Ok(body.as_str())
        );
        assert!(catalog_form("sample", "", 1, "", &filters("unlisted")).is_err());
    }

    #[test]
    fn archive_nonce_is_scoped_to_the_form_script() {
        assert_eq!(archive_nonce(r#"<script>nonce:"wrong"</script><script>var MnArchive={nonce: "public_7"}</script>"#).as_deref(),Ok("public_7"));
        assert!(archive_nonce(r#"<script>MnArchive={nonce:"a&b"}</script>"#).is_err());
        let form = catalog_form("sample", "", 2, "Luz & Sol", &[]).expect("valid form");
        assert_eq!(
            form,
            "action=mn_archive_filter&nonce=sample&paged=2&search=Luz%20%26%20Sol&orderby=views&media_type=&genre=&demographic=&status="
        );
    }
}
