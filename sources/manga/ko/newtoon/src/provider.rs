use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "연재 상태",
    options: &[("연재중", "ongoing"), ("완결", "completed")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[("최신순", "latest"), ("인기순", "popular")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르",
    options: &[
        ("전체", "all"),
        ("학원", "school"),
        ("액션", "action"),
        ("SF", "sf"),
        ("스토리", "story"),
        ("판타지", "fantasy"),
        ("BL/백합", "bl-yuri"),
        ("개그/코미디", "comedy"),
        ("연애/순정", "love"),
        ("드라마", "drama"),
        ("로맨스", "romance"),
        ("시대극", "historical"),
        ("스포츠", "sports"),
        ("일상", "daily"),
        ("추리/미스터리", "mystery"),
        ("공포/스릴러", "horror"),
        ("성인", "adult"),
        ("옴니버스", "omnibus"),
        ("에피소드", "episode"),
        ("무협", "martial"),
        ("소년", "boy"),
        ("기타", "other"),
    ],
};
const COMPANY: Select<'static> = Select {
    id: "company",
    label: "회사",
    options: &[
        ("전체", "all"),
        ("네이버", "naver"),
        ("다음", "daum"),
        ("카카오", "kakao"),
        ("레진", "lezhin"),
        ("투믹스", "toomics"),
        ("탑툰", "toptoon"),
        ("코미카", "comica"),
        ("배틀코믹", "battlecomics"),
        ("코믹GT", "comicgt"),
        ("케이툰", "ktoon"),
        ("애니툰", "anytoon"),
    ],
};
const DAY: Select<'static> = Select {
    id: "day",
    label: "요일",
    options: &[
        ("전체", "all"),
        ("월", "1"),
        ("화", "2"),
        ("수", "3"),
        ("목", "4"),
        ("금", "5"),
        ("토", "6"),
        ("일", "7"),
        ("열흘", "10"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        SORT.definition(),
        GENRE.definition(),
        COMPANY.definition(),
        DAY.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("webtoon/").ok_or(DENIED)?).map(|_| ())
}

fn next(data: &Value) -> Option<&str> {
    data["next"].as_str().filter(|s| !s.trim().is_empty())
}

fn advance(
    base: &str,
    cursor: &str,
    seen: &mut std::collections::BTreeSet<String>,
) -> ResultOf<String> {
    if cursor.len() > 512 || !seen.insert(cursor.to_owned()) {
        return Err(BAD.into());
    }
    let sep = if base.contains('?') { '&' } else { '?' };
    Ok(format!("{base}{sep}cursor={}", encode(cursor)))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/webtoon/")) {
        let path = format!(
            "webtoon/{}",
            decimal(
                raw.split(['?', '#'])
                    .next()
                    .ok_or(DENIED)?
                    .trim_end_matches('/')
            )?
        );
        return Ok(one_book(details(&path)?));
    }
    if n > 8 {
        return Err(LIMIT.into());
    }
    let args = if mode == "search" { filters } else { &[] };
    let status = if q.is_empty() {
        STATUS.selected(args)?.unwrap_or("ongoing")
    } else {
        "search"
    };
    let sort = if mode == "popular" {
        "popular"
    } else {
        SORT.selected(args)?.unwrap_or("latest")
    };
    let day = DAY.selected(args)?.unwrap_or("all");
    let genre = GENRE.selected(args)?.unwrap_or("all");
    let company = COMPANY.selected(args)?.unwrap_or("all");
    let base = format!(
        "{SITE}/api/webtoons?mode={status}&q={}&day={day}&genre={genre}&company={company}&sort={sort}",
        encode(q)
    );
    let mut url = base.clone();
    let mut seen = std::collections::BTreeSet::new();
    let mut books = vec![];
    for page in 1..=n {
        let response = xhr_json(&url)?;
        if page != n {
            let Some(cursor) = next(&response) else { break };
            url = advance(&base, cursor, &mut seen)?;
            continue;
        }
        let doc = Node::parse(response["html"].as_str().ok_or(BAD)?)?;
        for item in doc.select("article.webtoon-card")? {
            let route = href(&item.select_first("a[data-webtoon-link]")?.ok_or(BAD)?)?;
            let path = route.trim_end_matches('/');
            validate(path)?;
            books.push(book(
                path,
                &field(&item, "h2")?.ok_or(BAD)?,
                attr(&item, "img.webtoon-thumb", "src")?.as_deref(),
            )?);
        }
        return Ok(BookPage {
            books,
            has_next_page: n < 8
                && next(&response).is_some_and(|v| v.len() <= 512 && !seen.contains(v)),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first(".detail-copy")?.ok_or(BAD)?;
    let values: Vec<_> = info.select("p")?.iter().map(Node::text).collect();
    let value = |label: &str| {
        values
            .iter()
            .find_map(|s| s.strip_prefix(label))
            .map(|s| s.trim_start_matches([':', '：', ' ']))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let mut desc = vec![];
    desc.extend(value("회사"));
    desc.extend(field(&info, ".plain-text")?);
    let genres = value("장르")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key,
        title: field(&info, "h1")?.ok_or(BAD)?,
        author: value("작가"),
        genres,
        status: field(&info, ".status-badge")?,
        cover_url: cover(attr(&doc, ".detail-cover", "src")?.as_deref()),
        description: (!desc.is_empty()).then(|| desc.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n == 1 {
        let base = format!("{SITE}/api/{path}/episodes");
        let mut url = base.clone();
        let mut seen = std::collections::BTreeSet::new();
        loop {
            let response = xhr_json(&url)?;
            // The terminal response can omit the default empty items list.
            if response
                .as_object()
                .is_some_and(|obj| !obj.contains_key("items"))
                && next(&response).is_none()
            {
                break;
            }
            for item in array(&response["items"])? {
                let title = required(&item["wr_subject"])?;
                let number = title.split_once('화').and_then(|(text, _)| {
                    text.rsplit(|c: char| !c.is_ascii_digit() && c != '.')
                        .next()?
                        .parse()
                        .ok()
                });
                let id = item["wr_id"].as_u64().ok_or(BAD)?.to_string();
                chapters.push(chapter(path, &id, title, number)?);
                dates.push(
                    item["wr_datetime"]
                        .as_str()
                        .and_then(|s| s.split_once(' '))
                        .filter(|(d, t)| d.len() == 10 && t.len() == 8)
                        .map(|(d, t)| format!("{d}T{t}+09:00"))
                        .unwrap_or_default(),
                );
            }
            let Some(cursor) = next(&response) else { break };
            if seen.len() >= 7 || chapters.len() >= 4096 {
                return Err(LIMIT.into());
            }
            url = advance(&base, cursor, &mut seen)?;
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/episode/{}", decimal(id)?);
    let mut urls = vec![];
    for img in document(&url)?.select(".viewer-images img[data-viewer-image]")? {
        let src = img
            .attr("src")
            .filter(|s| !s.trim().is_empty())
            .ok_or(BAD)?;
        urls.push(omnira_source_sdk::host::utilities::join(&url, src.trim())?);
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}
