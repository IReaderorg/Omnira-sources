use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[
        ("실시간 랭킹", "ranking"),
        ("최근 업데이트", "updated"),
        ("인기작", "popular"),
        ("새로 추가됨", "new"),
    ],
};
const RATING: Select<'static> = Select {
    id: "rating",
    label: "등급",
    options: &[("일반", ""), ("성인", "adult")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르",
    options: &[
        ("전체", ""),
        ("액션", "1"),
        ("모험", "2"),
        ("코미디", "3"),
        ("드라마", "4"),
        ("판타지", "5"),
        ("역사", "13"),
        ("공포", "6"),
        ("무협", "15"),
        ("성인", "16"),
        ("미스터리", "7"),
        ("심리", "14"),
        ("로맨스", "8"),
        ("SF", "9"),
        ("일상", "10"),
        ("스포츠", "11"),
        ("스릴러", "12"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "상태",
    options: &[
        ("전체", ""),
        ("연재중", "0"),
        ("완결", "1"),
        ("휴재", "2"),
        ("중단", "3"),
        ("공개 예정", "4"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        RATING.definition(),
        GENRE.definition(),
        STATUS.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manhwa/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.pandatoons.com/"))
    {
        let mut path = local_path(raw.split('#').next().ok_or(DENIED)?)?;
        if path.starts_with("read/") {
            let doc = document(&format!("{SITE}/{path}"))?;
            path = href(
                &doc.select_first(".reader-toolbar a[href^='/manhwa/']")?
                    .ok_or(BAD)?,
            )?;
        }
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = if !q.is_empty() {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let ratings = (0..4)
            .map(|i| format!("rating%5B%5D={i}"))
            .collect::<Vec<_>>()
            .join("&");
        format!("{SITE}/search?searched=1&q={}&{ratings}", encode(q))
    } else {
        let mut args = vec![];
        match mode {
            "popular" => args.push("sort=popular".into()),
            "latest" => args.push("sort=updated".into()),
            _ => {
                for choice in [SORT, RATING, GENRE, STATUS] {
                    if let Some(value) = choice.selected(filters)?.filter(|s| !s.is_empty()) {
                        args.push(format!("{}={value}", choice.id));
                    }
                }
            }
        }
        args.push(format!("page={n}"));
        format!("{SITE}/browse?{}", args.join("&"))
    };
    let doc = document(&url)?;
    for card in doc.select("main .grid a.card[href^='/manhwa/']")? {
        let path = href(&card)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&card, ".title")?.ok_or(BAD)?,
            attr(&card, "img.cover", "src")?.as_deref(),
        )?);
    }
    let pager = field(&doc, ".pager .current")?.unwrap_or_default();
    let more = pager
        .split_once('/')
        .and_then(|(a, b)| Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?)))
        .is_some_and(|(current, last)| current < last);
    Ok(BookPage {
        books,
        has_next_page: q.is_empty() && more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first(".detail")?.ok_or(BAD)?;
    let mut names = vec![];
    let mut lines = vec![];
    let mut status = None;
    for row in info.select("table.facts tr")? {
        let cells = row.select("td")?;
        for pair in cells.windows(2) {
            let value = &pair[1];
            match pair[0].text().trim() {
                "작가" | "그림" => {
                    names.extend(value.select(".person-name")?.iter().map(Node::text))
                }
                "상태" => status = Some(value.text()),
                "유형" | "등급" => lines.push(value.text()),
                _ => {}
            }
        }
    }
    lines.extend(field(&info, ".alt-title")?);
    lines.extend(field(&info, ".synopsis")?);
    Ok(BookDetails {
        key,
        title: field(&info, "h1")?.ok_or(BAD)?,
        status,
        cover_url: cover(attr(&info, ".detail-cover img", "src")?.as_deref()),
        author: (!names.is_empty()).then(|| names.join(", ")),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        genres: info
            .select(".genre-tags .tag")?
            .iter()
            .map(Node::text)
            .collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let url = format!("{SITE}/{path}");
        let mut dates = vec![];
        let doc = document(&url)?;
        for row in doc.select("ul.chapters a.chapter-row")?.iter().rev() {
            let raw = row.attr("href").ok_or(BAD)?;
            let route = omnira_source_sdk::host::utilities::join(&url, raw.trim())?;
            let id = local_path(&route)?;
            dates.push(
                field(row, ".when")?
                    .filter(|s| s.len() == 10)
                    .map(|s| format!("{s}T00:00:00+09:00"))
                    .unwrap_or_default(),
            );
            if !id.starts_with("read/") {
                return Err(DENIED.into());
            }
            chapters.push(chapter(
                path,
                &id,
                &field(row, ".chapter-name")?.ok_or(BAD)?,
                None,
            )?);
        }
        upload_dates(&mut chapters, &dates);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

// Parse exactly one JSON array. Semicolons and closing brackets inside
// image URLs are data, and scripts following the assignment are unrelated.
fn page_array(source: &str) -> ResultOf<Option<Value>> {
    for (offset, _) in source.match_indices("READER_PAGES") {
        if source[..offset]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '$'))
        {
            continue;
        }
        let suffix = &source[offset + "READER_PAGES".len()..];
        let Some(raw) = suffix
            .trim_start()
            .strip_prefix('=')
            .map(str::trim_start)
            .filter(|s| s.starts_with('['))
        else {
            continue;
        };
        let mut stream = serde_json::Deserializer::from_str(raw).into_iter::<Value>();
        let data = stream.next().ok_or(BAD)?.map_err(|_| BAD)?;
        if !raw[stream.byte_offset()..].trim_start().starts_with(';') {
            return Err(BAD.into());
        }
        return Ok(Some(data));
    }
    Ok(None)
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    for script in doc.select("script")? {
        let Some(pages) = page_array(&script.outer_html())? else {
            continue;
        };
        let mut urls = vec![];
        for page in array(&pages)? {
            urls.push(image(SITE, required(page)?)?);
        }
        return Ok(Images::Direct(urls));
    }
    Err("source.removed".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignore_prefixed_names_and_keep_delimiters_inside_urls() {
        let script =
            r#"PRE_READER_PAGES = ["wrong"]; window.READER_PAGES = ["/a];v=1","/b"]; other();"#;
        assert_eq!(
            page_array(script),
            Ok(Some(serde_json::json!(["/a];v=1", "/b"])))
        );
        assert!(page_array("READER_PAGES = [] + later;").is_err());
    }
}
