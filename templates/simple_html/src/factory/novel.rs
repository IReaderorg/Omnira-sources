//! Small, independent parsers for common novel site conventions. Each one
//! accepts a caller-selected node so sites can still control page structure.
use super::{Definition, Use};
use nextreader_source_sdk::host::html::Node;
use nextreader_source_sdk::protocol::{ChapterItem, ChapterPageContent};

/// IReader SourceFactory.chapterFromElement uses ChapterInfo.extractChapterNumber
/// only when the source supplies no number. Neither the URL nor the order
/// is derived from this display value.
pub fn named_chapter(key: String, title: String) -> ChapterItem {
    ChapterItem {
        key,
        number: printed_number(&title),
        title,
        date_upload: None,
    }
}

fn printed_number(title: &str) -> Option<f32> {
    if title.len() > 2048 || !title.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let name = title.trim().to_ascii_lowercase();
    let mut rest = name.as_str();
    let mut fallback = [None; 4];
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let before = rest[..start].trim_end();
        let digits = &rest[start..];
        let tail = digits.trim_start_matches(|c: char| c.is_ascii_digit());
        rest = tail
            .strip_prefix('.')
            .filter(|s| s.as_bytes().first().is_some_and(u8::is_ascii_digit))
            .map_or(tail, |s| s.trim_start_matches(|c: char| c.is_ascii_digit()));
        let token = &digits[..digits.len() - rest.len()];
        let number = token.parse::<f32>().ok().filter(|n| n.is_finite());
        if ["chapter", "ch", "ch.", "episode", "ep", "ep."]
            .into_iter()
            .any(|tag| before.ends_with(tag))
        {
            return number;
        }
        // Preserve the upstream order when a volume and an episode occur
        // in the same title. An arbitrary year in prose has no number.
        let after = rest.trim_start();
        let index = if digits.len() == name.len()
            && (rest.starts_with(char::is_whitespace) || rest.starts_with(['-', ':', '.']))
        {
            0
        } else if before.ends_with('第') && after.starts_with(['章', '话']) {
            1
        } else if after.starts_with('화') {
            2
        } else if after.starts_with('話') {
            3
        } else {
            continue;
        };
        if fallback[index].is_none() {
            fallback[index] = number;
        }
    }
    fallback.into_iter().flatten().next()
}

/// Missing or unapproved artwork does not invalidate a readable book.
pub fn cover(
    def: &Definition<'_>,
    root: &Node,
    url: &str,
    selector: &str,
) -> Result<Option<String>, String> {
    let Some(image) = root.select_first(selector)? else {
        return Ok(None);
    };
    Ok(["data-src", "data-lazy-src", "data-original", "src"]
        .iter()
        .filter_map(|attr| image.attr(attr))
        .filter(|value| !value.trim().is_empty())
        .find_map(|value| def.link(url, value.trim(), Use::Cover).ok()))
}

/// A next anchor is a hint, never a request URL. Rebuild the next request
/// from the original search and filters. Reject cross-catalog and ambiguous
/// links even when another document origin is approved for the same source.
pub fn has_next(
    def: &Definition<'_>,
    doc: &Node,
    url: &str,
    selector: &str,
    parameter: &str,
    page: u32,
) -> Result<bool, String> {
    let next = page
        .max(1)
        .checked_add(1)
        .ok_or("factory.page")?
        .to_string();
    let path = url.split('?').next().unwrap_or(url).trim_end_matches('/');
    for node in doc.select(selector)? {
        let Some(href) = node.attr("href") else {
            continue;
        };
        let raw = href.trim().split('#').next().unwrap_or_default();
        let Ok(link) = def.link(url, raw, Use::Page) else {
            continue;
        };
        let Some((base, query)) = link.split_once('?') else {
            continue;
        };
        if base.trim_end_matches('/') != path {
            continue;
        }
        let mut values = query.split('&').filter_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == parameter).then_some(value)
        });
        if values.next() == Some(next.as_str()) && values.next().is_none() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Keep text from one element, including nested formatting.
pub fn text(root: &Node, selector: &str) -> Result<Option<String>, String> {
    Ok(root
        .select_first(selector)?
        .map(|node| node.text().trim().to_owned())
        .filter(|text| !text.is_empty()))
}

/// Map a status field using IReader's MangaInfo and common StatusParser.
/// Treat decorated English labels as whole words to distinguish "Incomplete".
pub fn status(value: &str) -> Option<String> {
    let label = value
        .rsplit_once([':', '：'])
        .map_or(value, |(_, label)| label)
        .trim();
    if label.len() > 96 {
        return None;
    }
    let normalized = label.to_lowercase();
    let state = match normalized.as_str() {
        "ongoing" | "on-going" | "on going" | "active" | "in progress" | "serializing"
        | "publishing" | "serialization" | "updating" | "continue" | "en cours"
        | "em andamento" | "devam ediyor" | "مستمر" | "مستمرة" | "连载中" => {
            "Ongoing"
        }
        "completed" | "complete" | "finished" | "end" | "ended" | "terminé" | "completo"
        | "concluído" | "tamamlandı" | "مكتمل" | "مكتملة" | "完结" => "Completed",
        "hiatus" | "on hiatus" | "on_hiatus" | "on hold" | "paused" | "suspended" | "en pause"
        | "pausado" | "ara verildi" | "متوقف" => "Hiatus",
        "cancelled" | "canceled" | "dropped" | "discontinued" | "annulé" | "cancelado"
        | "iptal edildi" | "ملغي" => "Cancelled",
        "licensed" => "Licensed",
        _ => normalized
            .split(|c: char| !c.is_alphanumeric())
            .find_map(|word| match word {
                "ongoing" => Some("Ongoing"),
                "complete" | "completed" => Some("Completed"),
                "hiatus" => Some("Hiatus"),
                _ => None,
            })?,
    };
    Some(state.into())
}

/// A heading alone is not a readable chapter. Some sites repeat it in
/// the first paragraph as well as in the page header.
pub fn with_title(
    mut pages: Vec<ChapterPageContent>,
    title: Option<String>,
) -> Result<Vec<ChapterPageContent>, String> {
    if pages.is_empty() {
        return Err("source.unavailable".into());
    }
    if let Some(title) = title
        && !title.trim().is_empty()
        && !matches!(pages.first(), Some(ChapterPageContent::Text { text }) if text.trim() == title)
    {
        pages.insert(0, ChapterPageContent::Text { text: title });
    }
    Ok(pages)
}

/// IReader ChapterReader removes busy subtrees before choosing a reader.
/// Use on a fixed list of reader selectors without nested commas. Once
/// outer_html detaches a paragraph, its busy ancestors are no longer visible.
pub fn reader_selector(selectors: &str) -> String {
    selectors
        .split(',')
        .map(|s| format!("{}:not([aria-busy=true]):not([aria-busy=true] *)", s.trim()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Keep sibling sections in document order. Use reader selectors that
/// also match the section when detached from its surrounding document.
pub fn section_html(doc: &Node, selector: &str) -> Result<String, String> {
    let mut nodes = doc.select(selector)?.into_iter();
    let mut html = String::new();
    while let Some(node) = nodes.next() {
        if !nodes.as_slice().is_empty() {
            // The ABI 1 host reparses the outer element as a fragment.
            // Its first match is this section itself. Only nested matches
            // are already included in its markup and consume later rows.
            for _ in node.select(selector)?.into_iter().skip(1) {
                nodes.next().ok_or("source.invalid_response")?;
            }
        }
        let fragment = node.outer_html();
        if fragment.is_empty() {
            return Err("source.invalid_response".into());
        }
        if html.len() + fragment.len() > 2 * 1024 * 1024 {
            return Err("source.limit".into());
        }
        html.push_str(&fragment);
    }
    if html.is_empty() {
        return Err("source.invalid_response".into());
    }
    Ok(html)
}
