use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::{html::Node, utilities},
    templates::catalog::Select,
};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Provider;

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("English", "en"), ("Español", "es")],
};

struct Series {
    book: BookItem,
    latest: i64,
    chapters: Vec<ChapterItem>,
}

fn normalized(raw: &str) -> String {
    raw.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => Some('a'),
            'é' | 'è' | 'ë' | 'ê' => Some('e'),
            'í' | 'ì' | 'ï' | 'î' => Some('i'),
            'ó' | 'ò' | 'ö' | 'ô' => Some('o'),
            'ú' | 'ù' | 'ü' | 'û' => Some('u'),
            'ñ' => Some('n'),
            'ç' => Some('c'),
            c if c.is_ascii_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

fn language(title: &str, categories: &Value) -> Option<&'static str> {
    let lower = title.to_lowercase();
    if lower.contains("español") {
        return Some("es");
    }
    if lower.contains("english") {
        return Some("en");
    }
    let ids = categories.as_array()?;
    if ids.iter().any(|v| v.as_u64() == Some(5)) {
        Some("en")
    } else if ids.iter().any(|v| v.as_u64() == Some(6)) {
        Some("es")
    } else {
        None
    }
}

// The chapter number may be inside the corner brackets or at the end
// of the localized title. A part belongs to its chapter, not a new work.
fn coordinates(raw: &str) -> Option<(&str, &str, Option<u32>)> {
    let (mut title, bracket) = raw.split_once('【').unwrap_or((raw, ""));
    title = title.trim();
    let suffix = bracket.trim_start_matches(|c: char| !c.is_ascii_digit());
    let number = if suffix.is_empty() {
        if let Some((prefix, last)) = title.rsplit_once(' ')
            && matches!(last.to_lowercase().as_str(), "english" | "español")
        {
            title = prefix.trim_end();
        }
        let (prefix, n) = title.rsplit_once(' ')?;
        title = prefix.trim_end();
        n
    } else {
        let n = suffix
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .next()?;
        if let Some((prefix, last)) = title.rsplit_once(' ')
            && last == n
        {
            title = prefix;
        }
        n
    };
    if !number.as_bytes().first()?.is_ascii_digit() || !number.parse::<f32>().ok()?.is_finite() {
        return None;
    }
    while let Some((prefix, last)) = title.rsplit_once(' ') {
        if !matches!(
            last.to_lowercase().as_str(),
            "chapter" | "english" | "español"
        ) {
            break;
        }
        title = prefix.trim_end();
    }
    let lower = bracket.to_lowercase();
    let part = if let Some((_, rest)) = lower.split_once("part") {
        let digits = rest.strip_prefix('e').unwrap_or(rest).trim_start();
        let n = digits
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse::<u32>()
            .ok()?;
        if n == 0 || n > 999 {
            return None;
        }
        Some(n)
    } else {
        None
    };
    (!title.is_empty()).then_some((title, number, part))
}

fn rendered(content: &Value) -> ResultOf<Node> {
    if !matches!(content.get("protected"), None | Some(Value::Bool(false))) {
        return Err(DENIED.into());
    }
    let doc = Node::parse(content["rendered"].as_str().ok_or(INVALID)?)?;
    if doc
        .select_first("input[type=password],form.post-password-form")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}

fn add_post(
    groups: &mut BTreeMap<String, Series>,
    row: &Value,
    id: u64,
    lang: &str,
) -> ResultOf<()> {
    // WordPress may return decomposed Spanish text. Recognize the language
    // marker before applying the fallback category or extracting its number.
    let raw = utilities::entities(row["title"]["rendered"].as_str().ok_or(INVALID)?)?
        .replace("n\u{303}", "ñ")
        .replace("N\u{303}", "Ñ");
    if language(&raw, &row["categories"]) != Some(lang) {
        return Ok(());
    }
    let Some((title, number, part)) = coordinates(&raw) else {
        return Ok(());
    };
    let slug = normalized(title);
    if slug.is_empty() || slug.len() > 160 {
        return Ok(());
    }
    let body = match rendered(&row["content"]) {
        Ok(doc) => doc,
        Err(reason) if reason == DENIED => return Ok(()),
        Err(reason) => return Err(reason),
    };
    let date = utilities::date(&format!("{}Z", row["date_gmt"].as_str().ok_or(INVALID)?))
        .map_err(|_| INVALID)?
        .checked_mul(1000)
        .ok_or(INVALID)?;
    let key = format!("{lang}/{slug}");
    let cover = body
        .select_first("img.alignleft")?
        .and_then(|n| n.attr("src"))
        .filter(|s| !s.contains('?'))
        .and_then(|url| SITE.image(&url).ok());
    let series = groups.entry(key.clone()).or_insert_with(|| Series {
        book: BookItem {
            key: key.clone(),
            title: title.into(),
            author: None,
            cover_url: None,
        },
        latest: i64::MIN,
        chapters: Vec::new(),
    });
    if series.book.cover_url.is_none() || (date > series.latest && cover.is_some()) {
        series.book.cover_url = cover;
    }
    if body.select_first("img[src]:not(.alignleft)")?.is_none() {
        return Ok(());
    }
    if date > series.latest {
        series.latest = date;
        series.book.title = title.into();
    }
    let (chapter_label, part_label) = if lang == "es" {
        ("Capítulo", "Parte")
    } else {
        ("Chapter", "Part")
    };
    let mut name = format!("{chapter_label} {number}");
    let mut index = number.parse::<f32>().map_err(|_| INVALID)?;
    if let Some(p) = part {
        name.push_str(&format!(" {part_label} {p}"));
        index += (p - 1) as f32 / p as f32;
    }
    series.chapters.push(ChapterItem {
        key: chapter_key(&key, &id.to_string()),
        title: name,
        number: Some(index),
        date_upload: Some(date),
    });
    Ok(())
}

// A complete, fresh index avoids persistent guest state. Reserve one GET
// for the selected post and fail closed if the site needs a larger sync.
fn index(lang: &str) -> ResultOf<BTreeMap<String, Series>> {
    if !matches!(lang, "en" | "es") {
        return Err(DENIED.into());
    }
    let mut groups = BTreeMap::new();
    let mut total = None;
    let mut last = 0;
    for page in 1..=3 {
        let reply = response(&format!(
            "{}/wp-json/wp/v2/posts?per_page=100&page={page}&orderby=id&order=asc&_fields=id%2Cslug%2Ctitle%2Cdate_gmt%2Ccategories%2Ccontent",
            SITE.base()
        ))?;
        let mut counts = reply
            .headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("x-wp-totalpages"));
        let count = counts
            .next()
            .and_then(|(_, s)| s.parse::<u32>().ok())
            .ok_or(UNSUPPORTED)?;
        if count > 3 {
            return Err(UNSUPPORTED.into());
        }
        if counts.next().is_some() || total.replace(count).is_some_and(|old| old != count) {
            return Err(INVALID.into());
        }
        let rows: Vec<Value> = serde_json::from_str(&reply.body).map_err(|_| INVALID)?;
        if rows.len() > 100 || (count == 0) != rows.is_empty() {
            return Err(INVALID.into());
        }
        for row in rows {
            let id = row["id"].as_u64().ok_or(INVALID)?;
            if id <= last {
                return Err(INVALID.into());
            }
            last = id;
            add_post(&mut groups, &row, id, lang)?;
        }
        if page >= count {
            break;
        }
    }
    groups.retain(|_, s| !s.chapters.is_empty());
    Ok(groups)
}

fn series(key: &str) -> ResultOf<Series> {
    let (lang, slug) = key.split_once('/').ok_or(DENIED)?;
    if slug.is_empty() || slug != normalized(slug) {
        return Err(DENIED.into());
    }
    index(lang)?.remove(key).ok_or_else(|| DENIED.into())
}

fn pages(chapter: &str) -> ResultOf<Vec<String>> {
    let (_, id) = chapter.split_once("/chapter/").ok_or(DENIED)?;
    let id = id.parse::<u64>().map_err(|_| DENIED)?;
    let data: Value = serde_json::from_str(&get(&format!(
        "{}/wp-json/wp/v2/posts/{id}?_fields=content",
        SITE.base()
    ))?)
    .map_err(|_| INVALID)?;
    let doc = rendered(&data["content"])?;
    let nodes = doc.select("img:not(.alignleft)")?;
    if nodes.is_empty() {
        return Err("source.unavailable".into());
    }
    if nodes.len() > 512 {
        return Err(LIMIT.into());
    }
    nodes
        .into_iter()
        .map(|n| {
            let raw = n.attr("src").ok_or(INVALID)?;
            if raw.contains('?') {
                return Err(DENIED.into());
            }
            links::absolute(&SITE, "", &raw)
        })
        .collect()
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition()]
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        match key.split_once('/') {
            Some(("en", _)) => "en",
            Some(("es", _)) => "es",
            _ => "multi",
        }
    }
    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANGUAGE.selected(filters)?.unwrap_or("en");
        let query = normalized(query);
        let mut rows = index(lang)?
            .into_values()
            .filter(|s| normalized(&s.book.title).contains(&query))
            .collect::<Vec<_>>();
        if listing == "latest" {
            rows.sort_by_key(|s| std::cmp::Reverse(s.latest));
        } else {
            rows.sort_by_key(|s| std::cmp::Reverse(s.chapters.len()));
        }
        let start = page
            .checked_sub(1)
            .and_then(|p| p.checked_mul(100))
            .ok_or(INVALID)? as usize;
        Ok(BookPage {
            has_next_page: rows.len().saturating_sub(start) > 100,
            books: rows
                .into_iter()
                .skip(start)
                .take(100)
                .map(|s| s.book)
                .collect(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let book = series(key)?.book;
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            cover_url: book.cover_url,
            author: None,
            description: None,
            status: None,
            genres: Vec::new(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut rows = series(key)?.chapters;
        rows.sort_by(|a, b| {
            b.number
                .partial_cmp(&a.number)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.date_upload.cmp(&a.date_upload))
        });
        Ok(rows)
    }
    fn images(&self, key: &str, chapter: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == chapter) {
            return Err(DENIED.into());
        }
        pages(chapter)
    }
    fn listed_pages(
        &self,
        _key: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(pages(&chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}
