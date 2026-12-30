use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

use crate::table::Table;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (kind, _) = path.split_once('/').ok_or(DENIED)?;
    if !matches!(kind, "manga" | "manhwa" | "manhua" | "doujinshi") || !path.ends_with('/') {
        return Err(DENIED.into());
    }
    work_path(path, &format!("{kind}/"))
}

fn load(path: &str) -> ResultOf<Table> {
    let page = format!("{SITE}/{path}");
    Table::decode(chapter_json(&format!("{page}q-data.json"), &page)?)
}

// The published Qwik tables also contain HTTP copies of CDN links.
// Keep direct URLs and let the existing cover and page policies check origins.
fn art(raw: &str) -> ResultOf<String> {
    let raw = raw.trim();
    if let Some(host_path) = raw.strip_prefix("http://") {
        return image(SITE, &format!("https://{host_path}"));
    }
    image(SITE, raw)
}

// Keiyoushi Dto.kt orders numbered image slots numerically, independently
// of JSON field order. Preserve the previous order for opaque slot names.
fn ordered(images: &serde_json::Map<String, Value>) -> ResultOf<Vec<&Value>> {
    let Some(mut slots) = images
        .iter()
        .map(|(k, v)| k.parse::<u32>().ok().map(|n| (n, v)))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(images.values().collect());
    };
    slots.sort_unstable_by_key(|(n, _)| *n);
    if slots.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(BAD.into());
    }
    Ok(slots.into_iter().map(|(_, image)| image).collect())
}

impl Table {
    fn card(&self, row: &Value) -> ResultOf<BookItem> {
        let kind = self.text(row, "type").ok_or(BAD)?.to_lowercase();
        let prefix = match kind.as_str() {
            "manhwa" | "manhua" | "doujinshi" => kind.as_str(),
            _ => "manga",
        };
        let path = format!("{prefix}/{}/", self.text(row, "slug").ok_or(BAD)?);
        validate(&path)?;
        book(
            &path,
            self.text(row, "title").ok_or(BAD)?,
            self.text(row, "poster")
                .and_then(|raw| art(raw).ok())
                .as_deref(),
        )
    }

    fn series(&self, path: &str) -> ResultOf<&Value> {
        let row = self
            .loaders()?
            .into_iter()
            .find(|r| r.get("chapters").is_some())
            .ok_or(BAD)?;
        if self.card(row)?.key != format!("{SITE}/{path}") {
            return Err(DENIED.into());
        }
        Ok(row)
    }
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q.strip_prefix(&format!("{SITE}/")) {
        let path = format!(
            "{}/",
            link.split(['?', '#'])
                .next()
                .ok_or(BAD)?
                .split('/')
                .take(2)
                .collect::<Vec<_>>()
                .join("/")
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (path, function) = match mode {
        "latest" => (String::new(), "aBKj8Qeh2MM"),
        "popular" => ("popular/".into(), "BFnMU0fpdeM"),
        _ if q.trim().is_empty() => ("popular/".into(), "BFnMU0fpdeM"),
        _ => (format!("search/{}/", encode(q.trim())), "HbSA6nELNQs"),
    };
    let table = if n == 1 {
        load(&path)?
    } else {
        Table::decode(qwik_more(&format!("{SITE}/{path}"), function, n)?)?
    };
    let list = if n == 1 {
        table
            .loaders()?
            .into_iter()
            .find(|v| {
                v.as_array().is_some_and(|rows| {
                    rows.iter()
                        .all(|r| table.at(r).is_ok_and(|item| item.get("slug").is_some()))
                })
            })
            .ok_or(BAD)?
    } else {
        table.at(&table.entry)?
    };
    let books = array(list)?
        .iter()
        .map(|r| table.card(table.at(r)?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(BookPage {
        has_next_page: books.len() >= 24,
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let table = load(path)?;
    let row = table.series(path)?;
    let card = table.card(row)?;
    let mut authors = vec![];
    let mut genres = vec![table.text(row, "type").ok_or(BAD)?.to_string()];
    if let Ok(values) = table.at(&row["taxonomy_relation"]) {
        for r in array(values)? {
            let tag = table.at(&table.at(r)?["taxonomy"])?;
            let Some(name) = table.text(tag, "name").filter(|s| *s != "Unknown") else {
                continue;
            };
            match table.text(tag, "type") {
                Some("author" | "artist") => authors.push(name),
                Some("genre") if !genres.iter().any(|g| g.eq_ignore_ascii_case(name)) => {
                    genres.push(name.into())
                }
                _ => {}
            }
        }
    }
    Ok(BookDetails {
        key: card.key,
        title: card.title,
        cover_url: card.cover_url,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: table.text(row, "synopsis").map(str::to_owned),
        status: table.text(row, "status").map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let table = load(path)?;
    let series = table.series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for item in array(table.at(&series["chapters"])?)? {
        let number = table.at(&table.at(item)?["chapter"])?.as_f64().ok_or(BAD)?;
        dates.push(
            table
                .text(table.at(item)?, "created_at")
                .unwrap_or_default()
                .trim_start_matches('\u{6}')
                .to_owned(),
        );
        chapters.push(chapter(
            path,
            &number.to_string(),
            &format!("Chapter {number}"),
            Some(number as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication: Publication::titled(table.text(series, "title").ok_or(BAD)?),
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let table = load(&format!("{path}chapter-{id}/"))?;
    let data = table
        .loaders()?
        .into_iter()
        .find_map(|v| v.get("data"))
        .ok_or(BAD)?;
    let list = table.at(&table.at(data)?["chapters"])?;
    let ch = table.at(array(list)?.first().ok_or(BAD)?)?;
    if let Some(number) = ch.get("chapter")
        && table.at(number)?.as_f64().ok_or(BAD)?.to_string() != id
    {
        return Err(DENIED.into());
    }
    let images = table.at(&ch["images"])?.as_object().ok_or(BAD)?;
    if images.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut urls = vec![];
    for r in ordered(images)? {
        let src = table.text(table.at(r)?, "src").ok_or(BAD)?;
        urls.push(art(src)?);
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_slot_aliases_are_ambiguous() {
        let slots =
            serde_json::Map::from_iter([("1".into(), Value::Null), ("01".into(), Value::Null)]);
        assert!(ordered(&slots).is_err());
    }
}
