//! BlackArmy.kt, Filters.kt and Dto.kt. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as encode, templates::catalog::Select,
};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Provider;

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Trier par",
    options: &[
        ("Plus populaires", "popular"),
        ("Dernières sorties", "latest"),
        ("Ordre A-Z", "az"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Statut",
    options: &[
        ("Tous", ""),
        ("En cours", "En cours"),
        ("Terminé", "Terminé"),
        ("En pause", "Hiatus"),
    ],
};

fn slug(value: &str) -> ResultOf<&str> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(DENIED.into());
    }
    Ok(value)
}
fn series(href: &str) -> ResultOf<&str> {
    let raw = href.strip_prefix(SITE.base()).unwrap_or(href);
    slug(
        raw.strip_prefix("/manga/")
            .ok_or(DENIED)?
            .trim_end_matches('/'),
    )
}
fn id(raw: &str) -> ResultOf<&str> {
    let number = raw
        .strip_prefix(SITE.base())
        .unwrap_or(raw)
        .strip_prefix("/?p=")
        .ok_or(DENIED)?;
    if number.starts_with('0')
        || number.is_empty()
        || number.len() > 16
        || !number.bytes().all(|c| c.is_ascii_digit())
    {
        return Err(DENIED.into());
    }
    Ok(number)
}

fn document(path: &str) -> ResultOf<Node> {
    let doc = Node::parse(&get(&SITE.image(path)?)?)?;
    if doc
        .select_first("input[type=password],form#loginform")?
        .is_some()
    {
        return Err("source.authentication".into());
    }
    Ok(doc)
}
fn text(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(selector)?
        .map(|el| el.text().trim().to_string())
        .filter(|value| !value.is_empty()))
}

// Match only the final WordPress thumbnail size, leaving the original file name intact.
fn original(src: &str) -> String {
    if let Some((stem, ext)) = src.rsplit_once('.')
        && !ext.is_empty()
        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
        && let Some((base, size)) = stem.rsplit_once('-')
        && let Some((w, h)) = size.split_once('x')
        && [w, h]
            .iter()
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    {
        return format!("{base}.{ext}");
    }
    src.to_owned()
}

fn radar(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<String> {
    if n == 0 {
        return Err(INVALID.into());
    }
    let path = if n == 1 {
        "/radar/".into()
    } else {
        format!("/radar/page/{n}/")
    };
    let mut params = vec![];
    let sort = match mode {
        "popular" | "latest" => mode,
        "search" => {
            if !q.is_empty() {
                params.push(format!("r_search={}", encode(&q.replace('\'', "’"))));
            }
            SORT.selected(filters)?.unwrap_or("popular")
        }
        _ => return Err(UNSUPPORTED.into()),
    };
    params.push(format!("r_sort={sort}"));
    if mode == "search" {
        if let Some(status) = STATUS.selected(filters)?.filter(|v| !v.is_empty()) {
            params.push(format!("r_status={}", encode(status)));
        }
        if let Some(raw) = filters
            .iter()
            .find(|v| v.id == "genre")
            .map(|v| v.value.trim())
            .filter(|v| !v.is_empty())
        {
            let form = document("/radar/")?;
            let mut selected = None;
            for option in form.select("select[name=r_genre] option")? {
                if let Some(value) = option.attr("value")
                    && !matches!(value.as_str(), "" | "novel")
                    && (value == raw || option.text().trim() == raw)
                {
                    selected = Some(value);
                    break;
                }
            }
            params.push(format!("r_genre={}", encode(&selected.ok_or(UNSUPPORTED)?)));
        }
    }
    Ok(format!("{path}?{}", params.join("&")))
}

fn detail_path(key: &str) -> ResultOf<String> {
    Ok(format!("/manga/{}/", slug(key)?))
}

// Use only the current public chapter form. A changed or missing form is not actionable.
fn chapter_form(doc: &Node) -> ResultOf<String> {
    for script in doc.select("script")? {
        let code = script.text();
        let Some((_, form)) = code.split_once("'check_chapter'") else {
            continue;
        };
        let (_, tail) = form.split_once("'nonce', '").ok_or(INVALID)?;
        let (field, _) = tail.split_once('\'').ok_or(INVALID)?;
        if field.is_empty()
            || field.len() > 64
            || !field
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(INVALID.into());
        }
        return Ok(field.into());
    }
    Err(UNSUPPORTED.into())
}

fn pages(work: &str, part: &str) -> ResultOf<Vec<String>> {
    let (_, number) = part.split_once("/chapter/").ok_or(DENIED)?;
    let path = format!("/?p={number}");
    id(&path)?;
    let doc = document(&path)?;
    if doc.select_first(".chapter-vip-badge")?.is_some() {
        return Err("source.subscription".into());
    }
    if let Some(link) = doc.select_first("a.nav-manga-title")?
        && series(&link.attr("href").ok_or(DENIED)?)? != work
    {
        return Err(DENIED.into());
    }
    let form = chapter_form(&doc)?;
    let payload = form_lookup(
        &SITE,
        "/wp-admin/admin-ajax.php",
        &format!("action=check_chapter&chapitre_id={number}&nonce={form}"),
    )?;
    let result: Value = serde_json::from_str(&payload).map_err(|_| INVALID)?;
    let data = &result["data"];
    if result["success"] == false || data["locked"].as_bool().ok_or(DENIED)? {
        return Err("source.subscription".into());
    }
    let rows = data["images"].as_array().ok_or(INVALID)?;
    rows.iter()
        .map(|v| links::absolute(&SITE, &path, v.as_str().ok_or(INVALID)?))
        .collect()
}

// Published dates are local midnights in Paris. Since 1996 summer
// time starts and ends after midnight on the last Sunday of March and October.
fn published(raw: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    let (date, year) = raw.trim().split_once(", ")?;
    let (month, day) = date.split_once(' ')?;
    let month = MONTHS.iter().position(|v| month.to_lowercase() == *v)? + 1;
    let year = year.parse::<u32>().ok().filter(|n| *n >= 1996)?;
    let midnight = time::timestamp(&format!("{year}-{month:02}-{day}T00:00:00Z"))?;
    let last_sunday = |month: u8| -> Option<i64> {
        let last = time::timestamp(&format!("{year}-{month:02}-31T00:00:00Z"))?;
        Some(last - (last.div_euclid(86_400_000) + 4).rem_euclid(7) * 86_400_000)
    };
    let summer = midnight > last_sunday(3)? && midnight <= last_sunday(10)?;
    Some(midnight - if summer { 7_200_000 } else { 3_600_000 })
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            STATUS.definition(),
            FilterDef::Text {
                id: "genre".into(),
                label: "Genre".into(),
            },
        ]
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        n: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if listing == "search" && q.starts_with("https://") {
            let mut books = vec![];
            if n == 1 {
                let key = if q.starts_with(&format!("{}/chapitre/", SITE.base()))
                    || q.starts_with(&format!("{}/?p=", SITE.base()))
                {
                    let path = q.strip_prefix(SITE.base()).ok_or(DENIED)?;
                    if let Some(name) = path.strip_prefix("/chapitre/") {
                        slug(name.trim_end_matches('/'))?;
                    } else {
                        id(path)?;
                    }
                    let link = document(path)?
                        .select_first("a.nav-manga-title")?
                        .ok_or(INVALID)?
                        .attr("href")
                        .ok_or(INVALID)?;
                    series(&link)?.to_owned()
                } else {
                    series(q)?.to_owned()
                };
                let d = self.details(&key)?;
                books.push(BookItem {
                    key,
                    title: d.title,
                    author: d.author,
                    cover_url: d.cover_url,
                });
            }
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let path = radar(listing, q, n, filters)?;
        let doc = document(&path)?;
        let mut books = vec![];
        let mut seen = BTreeSet::new();
        for card in doc.select(".radar-card")? {
            let link = card.select_first("a.radar-cover-wrap")?.ok_or(INVALID)?;
            let href = link.attr("href").ok_or(INVALID)?;
            let Ok(key) = series(&href) else {
                continue;
            };
            if !seen.insert(key.to_string()) {
                continue;
            }
            let cover_url = link.select_first("img")?.and_then(|img| {
                ["data-src", "src"]
                    .into_iter()
                    .filter_map(|a| img.attr(a))
                    .find_map(|v| links::absolute(&SITE, &path, &original(&v)).ok())
            });
            books.push(BookItem {
                key: key.into(),
                title: text(&card, ".radar-manga-title")?.ok_or(INVALID)?,
                cover_url,
                author: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first(".radar-pagination a.next")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let path = detail_path(key)?;
        let doc = document(&path)?;
        let mut author = None;
        for group in doc.select(".serie-meta-grid .meta-group")? {
            if text(&group, ".meta-label")?.as_deref() == Some("Auteur") {
                author = text(&group, ".meta-value")?.filter(|s| s != "Inconnu");
            }
        }
        let mut genres = vec![];
        for tag in doc.select(".badge-type-main,.genre-link")? {
            let name = tag.text();
            if !name.is_empty() && !genres.contains(&name) {
                genres.push(name);
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, "h1.serie-title")?.ok_or(INVALID)?,
            author,
            description: text(&doc, "#synopsis-content")?,
            genres,
            status: match text(&doc, ".stat-item:has(.fa-clock)")?.as_deref() {
                Some("En cours") => Some("Ongoing".into()),
                Some("Terminé") => Some("Completed".into()),
                Some("Hiatus") => Some("Hiatus".into()),
                _ => None,
            },
            cover_url: doc
                .select_first("meta[property='og:image']")?
                .and_then(|m| links::absolute(&SITE, &path, &m.attr("content")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let doc = document(&detail_path(key)?)?;
        let mut chapters = vec![];
        let mut seen = BTreeSet::new();
        for row in doc.select("a.chapter-card")? {
            if row.select_first(".chapter-vip-badge")?.is_some() {
                continue;
            }
            let link = row.attr("href").ok_or(INVALID)?;
            let Ok(number) = id(&link) else { continue };
            if !seen.insert(number.to_owned()) {
                continue;
            }
            let title = text(&row, ".chapter-card-title")?.ok_or(INVALID)?;
            let chapter_number = title
                .strip_prefix("Chapitre ")
                .and_then(|s| s.split_whitespace().next()?.parse::<f32>().ok())
                .filter(|f| f.is_finite() && *f >= 0.0);
            chapters.push(ChapterItem {
                key: chapter_key(key, number),
                title,
                number: chapter_number,
                date_upload: text(&row, ".chapter-card-date")?
                    .as_deref()
                    .and_then(published),
            });
        }
        Ok(chapters)
    }
    fn images(&self, work: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|row| row.key == part) {
            return Err(DENIED.into());
        }
        pages(work, part)
    }
    fn listed_pages(
        &self,
        work: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(pages(work, &row.key)?
            .into_iter()
            .map(|v| (v, None))
            .collect())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_public_paths() {
        assert_eq!(id("https://blackarmy.fr/?p=27").as_deref(), Ok("27"));
        for raw in ["/?p=0", "/?p=27&edit=1", "https://invalid.example/?p=27"] {
            assert!(id(raw).is_err());
        }
        assert!(series("/manga/a/../b").is_err());
    }
    #[test]
    fn thumbnails() {
        assert_eq!(original("/a-b-210x400.jpg"), "/a-b.jpg");
        assert_eq!(original("/a-2026.jpg"), "/a-2026.jpg");
    }
    #[test]
    fn paris_midnight() {
        assert_eq!(published("janvier 1, 2024"), Some(1704063600000));
        assert_eq!(published("juillet 1, 2024"), Some(1719784800000));
        assert_eq!(published("février 30, 2024"), None);
    }
}
