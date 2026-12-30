use crate::{ORIGINS, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const FRONT: Select<'static> = Select {
    id: "front",
    label: "사이트",
    options: &[("나미툰", "namee"), ("머니툰", "mtoon"), ("무료툰", "foc")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "상태",
    options: &[("연재중", "연재중"), ("완결", "완결")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르",
    options: &[
        ("전체", "전체"),
        ("판타지", "판타지"),
        ("액션", "액션"),
        ("개그", "개그"),
        ("미스터리", "미스터리"),
        ("로맨스", "로맨스"),
        ("드라마", "드라마"),
        ("무협", "무협"),
        ("스포츠", "스포츠"),
        ("일상", "일상"),
        ("학원", "학원"),
        ("성인", "성인"),
        ("BL", "BL"),
        ("SF", "SF"),
        ("시대극", "시대극"),
        ("기타", "기타"),
    ],
};
const DAY: Select<'static> = Select {
    id: "day",
    label: "요일",
    options: &[
        ("전체", ""),
        ("월", "1"),
        ("화", "2"),
        ("수", "3"),
        ("목", "4"),
        ("금", "5"),
        ("토", "6"),
        ("일", "0"),
        ("열흘", "7"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        FRONT.definition(),
        STATUS.definition(),
        GENRE.definition(),
        DAY.definition(),
    ]
}

fn front(key: &str) -> ResultOf<&'static str> {
    FRONT
        .options
        .iter()
        .position(|(_, slug)| *slug == key)
        .and_then(|i| ORIGINS.get(i))
        .copied()
        .ok_or_else(|| DENIED.into())
}

// A query string is not an illustrated work key. Preserve absolute ABI 1
// records while the three current fronts use stable, distinct paths.
const WORK: &str = "toon/";
#[derive(Default)]
pub struct Front;
impl Profile for Front {
    const RELATIVE_PREFIX: Option<&'static str> = Some(WORK);
}

fn split(path: &str) -> ResultOf<(&str, &str)> {
    let (key, id) = match path.strip_prefix(WORK) {
        Some(rest) => rest.split_once('/'),
        None => path.split_once("/list.php?i="),
    }
    .ok_or(DENIED)?;
    Ok((front(key)?, decimal(id)?))
}

pub fn validate(path: &str) -> ResultOf<()> {
    split(path).map(|_| ())
}

fn entries(host: &str, args: &str, n: u32) -> ResultOf<Vec<Value>> {
    let url = format!("{host}/more.php?{args}&c={}", (n - 1) * 30);
    let data = form_query(&url, "")?;
    Ok(array(&data)?.to_vec())
}

fn search(host: &str, q: &str, n: u32) -> ResultOf<(Vec<Value>, bool)> {
    let escaped = encode(&q.replace('\'', "_"));
    let mut rows = vec![];
    let mut more = false;
    for &(_, state) in STATUS.options {
        let mut chunk = entries(
            host,
            &format!("search={escaped}&wt_fin={}", encode(state)),
            n,
        )?;
        more |= chunk.len() == 30;
        rows.append(&mut chunk);
    }
    Ok((rows, more))
}

fn query_id<'a>(query: &'a str, name: &str) -> ResultOf<&'a str> {
    let mut values = query
        .split('#')
        .next()
        .ok_or(DENIED)?
        .split('&')
        .filter_map(|part| part.strip_prefix(name));
    let id = values.next().ok_or(DENIED)?;
    if values.next().is_some() {
        return Err(DENIED.into());
    }
    decimal(id)
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    for (i, &host) in ORIGINS.iter().enumerate() {
        if let Some(arg) = q.strip_prefix(&format!("{host}/list.php?")) {
            let path = format!("{WORK}{}/{}", FRONT.options[i].1, query_id(arg, "i=")?);
            return Ok(one_book(details(&path)?));
        }
    }
    let key = FRONT.selected(filters)?.unwrap_or("namee");
    let host = front(key)?;
    let (rows, has_next_page) = if q.is_empty() {
        let state = encode(STATUS.selected(filters)?.unwrap_or("연재중"));
        let condition = match DAY.selected(filters)?.filter(|s| !s.is_empty()) {
            Some(day) => format!("w={day}"),
            None => format!(
                "cate={}",
                encode(GENRE.selected(filters)?.unwrap_or("전체"))
            ),
        };
        let rows = entries(host, &format!("wt_fin={state}&{condition}"), n)?;
        let more = rows.len() == 30;
        (rows, more)
    } else {
        search(host, q, n)?
    };
    let mut books = vec![];
    for row in rows {
        let path = format!("{WORK}{key}/{}", decimal(required(&row["wt_idx"])?)?);
        let thumb = row["wt_thumb"]
            .as_str()
            .map(|s| format!("{host}/img/data/webtoon/{s}"));
        let mut item = book(&path, required(&row["wt_title"])?, thumb.as_deref())?;
        item.key = path;
        item.author = row["wt_author"].as_str().map(str::to_owned);
        books.push(item);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (host, id) = split(path)?;
    let doc = document(&format!("{host}/list.php?i={id}"))?;
    let title = attr(&doc, ".book[data-title]", "data-title")?.ok_or(BAD)?;
    let (rows, _) = search(host, &title, 1)?;
    let entry = rows
        .into_iter()
        .find(|v| v["wt_idx"] == id)
        .unwrap_or_default();
    let info = |name: &str| entry[name].as_str().map(str::to_owned);
    let mut lines = vec![];
    lines.extend(info("wt_company"));
    lines.extend(field(
        &doc,
        ".list_p_detail, .td_txt, .list_page_head_content p",
    )?);
    let text = field(&doc, ".cate_type span:last-child, .toon_cate_btn")?
        .or_else(|| info("wt_genre"))
        .unwrap_or_default();
    let mut genres = vec![];
    for name in text
        .split([',', '/'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !genres.iter().any(|s| s == name) {
            genres.push(name.to_string());
        }
    }
    let src = attr(
        &doc,
        ".list_p_img img, .toon_sum_img img, .list_page_head img",
        "src",
    )?
    .and_then(|s| image(host, &s).ok());
    Ok(BookDetails {
        key: if path.starts_with(WORK) {
            path.to_owned()
        } else {
            format!("{SITE}/{path}")
        },
        title,
        author: info("wt_author"),
        cover_url: cover(src.as_deref()),
        genres,
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        status: info("wt_fin"),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let (host, id) = split(path)?;
        let url = format!("{host}/list.php?i={id}");
        let doc = document(&url)?;
        let mut dates = vec![];
        for row in doc.select(".list_data li")? {
            let Some(link) = row.select_first("a[href*='detail.php']")? else {
                continue;
            };
            let href = link.attr("href").ok_or(BAD)?;
            let url = omnira_source_sdk::host::utilities::join(&url, href.trim())?;
            let query = url
                .strip_prefix(&format!("{host}/detail.php?"))
                .ok_or(DENIED)?;
            let wi = query_id(query, "wi=")?;
            chapters.push(chapter(path, wi, &link.text(), None)?);
            dates.push(
                field(&row, ".l_d_d")?
                    .filter(|s| s.len() == 10)
                    .map(|s| format!("{s}T00:00:00+09:00"))
                    .unwrap_or_default(),
            );
        }
        upload_dates(&mut chapters, &dates);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (host, _) = split(path)?;
    let doc = document(&format!("{host}/detail.php?wi={}", decimal(id)?))?;
    let mut urls = vec![];
    for img in doc.select(".toon_view img")? {
        urls.push(image(host, &img.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn front_keys_cannot_be_paths_or_queries() {
        assert_eq!(split("toon/foc/4"), split("foc/list.php?i=4"));
        assert!(split("toon/foc/4?i=7").is_err());
        assert!(split("toon/namee/../4").is_err());
        assert!(split("toon/other/4").is_err());
    }
    #[test]
    fn reject_ambiguous_links() {
        assert_eq!(query_id("x=3&wi=7#end", "wi="), Ok("7"));
        assert!(query_id("wi=1&wi=2", "wi=").is_err());
    }
}
