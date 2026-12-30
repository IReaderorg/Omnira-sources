// SPDX-License-Identifier: Apache-2.0
//! Keiyoushi src/ja/linemanga, anonymous ordinary-image branch only.
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

#[derive(Default)]
pub struct Line;

impl Profile for Line {
    const RELATIVE_PREFIX: Option<&'static str> = Some("product/");
}

const DAILY: &str = "daily_list";
const RANKING: &str = "periodic/gender_ranking";
const GENRE: &str = "genre_list";
const CATEGORIES: &[(&str, &str, &str)] = &[
    ("月曜日", DAILY, "2"),
    ("火曜日", DAILY, "3"),
    ("水曜日", DAILY, "4"),
    ("木曜日", DAILY, "5"),
    ("金曜日", DAILY, "6"),
    ("土曜日", DAILY, "7"),
    ("日曜日", DAILY, "1"),
    ("総合ランキング", RANKING, "0"),
    ("少年・青年ランキング", RANKING, "1"),
    ("少女・女性ランキング", RANKING, "2"),
    ("バトル・アクション", GENRE, "0001"),
    ("ファンタジー・SF", GENRE, "0002"),
    ("恋愛", GENRE, "0003"),
    ("スポーツ", GENRE, "0004"),
    ("ミステリー・ホラー", GENRE, "0005"),
    ("裏社会・アングラ", GENRE, "0006"),
    ("ヒューマンドラマ", GENRE, "0007"),
    ("歴史・時代", GENRE, "0008"),
    ("コメディ・ギャグ", GENRE, "0009"),
    ("その他", GENRE, "ffff"),
];

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Select {
        id: "category".into(),
        label: "カテゴリー".into(),
        options: CATEGORIES.iter().map(|(s, _, _)| (*s).into()).collect(),
    }]
}

fn id(value: &str) -> ResultOf<&str> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(DENIED.into());
    }
    Ok(value)
}

// A query string is not persistent book identity. Rebuild the public query
// from the selected product ID and retain its E/S/Z edition discriminator.
fn product(path: &str) -> ResultOf<&str> {
    let value = id(path.strip_prefix("product/").ok_or(DENIED)?)?;
    if value.len() < 2 || !value.starts_with(['E', 'S', 'Z']) {
        return Err(DENIED.into());
    }
    Ok(value)
}

pub fn validate(path: &str) -> ResultOf<()> {
    product(path).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let (route, nested) = if mode == "popular" {
        (format!("{RANKING}?gender=0&page={page}"), true)
    } else if !q.is_empty() {
        (
            format!("search_product/list?word={}&page={page}", encode(q)),
            true,
        )
    } else {
        let selected = filter_text(filters, "category");
        let &(_, route, choice) = CATEGORIES
            .iter()
            .find(|(label, _, _)| *label == selected)
            .unwrap_or(&CATEGORIES[0]);
        let parameter = match route {
            DAILY => "week_day",
            GENRE => "genre_id",
            _ => "gender",
        };
        (
            format!("{route}?page={page}&{parameter}={choice}"),
            route == RANKING,
        )
    };
    let data = xhr_json(&format!("{SITE}/api/{route}"))?;
    let body = if nested { &data["result"] } else { &data };
    let rows = body.get("items").or_else(|| body.get("rows")).ok_or(BAD)?;
    let mut books = vec![];
    for row in array(rows)? {
        if row["is_light_novel"] == true {
            continue;
        }
        let path = format!("product/{}", required(&row["id"])?);
        validate(&path)?;
        books.push(BookItem {
            key: path,
            title: required(&row["name"])?.to_owned(),
            author: None,
            cover_url: cover(row["thumbnail"].as_str()),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: body["pager"]["hasNext"] == true,
    })
}

fn load(path: &str) -> ResultOf<Value> {
    let product = product(path)?;
    let options = if product.starts_with('E') {
        ""
    } else {
        "&need_read_info=1&rows=1000&is_periodic=1"
    };
    let mut value = xhr_json(&format!(
        "{SITE}/api/book/product_list?product_id={product}{options}"
    ))?;
    let info = &value["result"]["product"];
    if !info.is_object() {
        return Err(BAD.into());
    }
    if info["is_restricted18"] == true || info["is_light_novel"] == true {
        return Err(DENIED.into());
    }
    Ok(value["result"].take())
}

fn title(product: &Value) -> ResultOf<&str> {
    product["series_name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map_or_else(|| required(&product["name"]), Ok)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let response = load(path)?;
    let info = &response["product"];
    let authors = info["authors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["name"].as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let description = ["caption", "explanation", "periodic_description"]
        .into_iter()
        .filter_map(|field| info[field].as_str())
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(BookDetails {
        key: path.to_owned(),
        title: title(info)?.to_owned(),
        author: (!authors.is_empty()).then_some(authors),
        cover_url: cover(info["thumbnail"].as_str()),
        description: (!description.is_empty()).then_some(description),
        genres: info["genre_name"]
            .as_str()
            .map(str::to_owned)
            .into_iter()
            .collect(),
        status: info["conclusion"]
            .as_bool()
            .map(|b| if b { "Completed" } else { "Ongoing" }.into()),
    })
}

pub fn chapters(path: &str, page: u32) -> ResultOf<Index> {
    let mut page_rows = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if page != 1 {
        return Ok(page_rows.into());
    }
    let bundled = product(path)?.starts_with('E');
    let result = load(path)?;
    let list = array(&result["rows"])?;
    if result["pager"]["hasNext"] == true
        || (!bundled && list.len() >= 1000 && result["pager"]["hasNext"] != false)
    {
        return Err(LIMIT.into());
    }
    let mut dates = vec![];
    for row in list {
        // A previous purchase or expiring loan does not establish free access.
        if row["selling_buy_price"].as_i64() != Some(0) || !row["expired_on"].is_null() {
            continue;
        }
        let name = required(&row["name"])?;
        let label = row["series_name"]
            .as_str()
            .and_then(|s| name.strip_prefix(s))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(name);
        let position = row["volume"]
            .as_u64()
            .filter(|v| *v < 1_000_000)
            .ok_or(BAD)?
            + 1;
        page_rows.chapters.push(chapter(
            path,
            id(required(&row["id"])?)?,
            label,
            (!bundled).then_some(position as f32),
        )?);
        dates.push(
            row["permit_start"]
                .as_str()
                .unwrap_or_default()
                .replace('/', "-"),
        );
    }
    if page_rows.chapters.is_empty() {
        return Err(DENIED.into());
    }
    upload_dates(&mut page_rows.chapters, &dates);
    if bundled {
        page_rows.chapters.reverse();
    }
    Ok(Index {
        page: page_rows,
        publication: Publication::titled(title(&result["product"])?),
    })
}

// Read only the publisher's ordinary imgs[n] records. No script execution,
// portal page maps, replacement requests or credentialed viewer fallback.
fn ordinary(body: &str) -> ResultOf<Images> {
    let mut expected = None;
    let mut url_due = false;
    let mut urls = vec![];
    for line in body.lines().map(str::trim) {
        if line.starts_with("portal_pages[")
            || line.starts_with("'hc'")
            || line.starts_with("'bwd'")
        {
            return Err(DENIED.into());
        }
        if let Some(rest) = line.strip_prefix("isPortal") {
            let value = rest.trim_start().strip_prefix(['=', ':']).ok_or(DENIED)?;
            if value.trim_end_matches([';', ',']).trim() != "false" {
                return Err(DENIED.into());
            }
        } else if let Some(rest) = line.strip_prefix("imgs[") {
            let (index, suffix) = rest.split_once(']').ok_or(BAD)?;
            let n = decimal(index)?.parse::<u32>().map_err(|_| BAD)?;
            if url_due
                || !suffix.trim_start().starts_with('=')
                || expected.map_or(n > 1, |x| x != n)
            {
                return Err(BAD.into());
            }
            if n > 1024 {
                return Err(LIMIT.into());
            }
            expected = Some(n + 1);
            url_due = true;
        } else if let Some(rest) = line.strip_prefix("'url'") {
            if !url_due {
                return Err(BAD.into());
            }
            let raw = rest
                .trim_start()
                .strip_prefix(':')
                .ok_or(BAD)?
                .trim()
                .trim_end_matches([',', ';'])
                .trim_end();
            let src = raw
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .filter(|s| !s.contains('\''))
                .ok_or(BAD)?;
            url_due = false;
            if !src.contains("inline_ads_banner") {
                origin(src)?;
                urls.push(src.to_owned());
            }
        }
    }
    if urls.is_empty() || url_due || urls.len() > 1024 {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}

pub fn images(_: &Selection<'_>, key: &str) -> ResultOf<Images> {
    let doc = xhr_document(&format!("{SITE}/book/viewer?id={}", id(key)?))?;
    let mut viewer = None;
    for script in doc.select("script:not([src])")? {
        let text = script.text();
        if text.lines().map(str::trim_start).any(|s| {
            s.starts_with("portal_pages[") || (s.starts_with("isPortal") && s.contains("true"))
        }) {
            return Err(DENIED.into());
        }
        if text.lines().any(|s| s.trim_start().starts_with("imgs["))
            && viewer.replace(text).is_some()
        {
            return Err(BAD.into());
        }
    }
    ordinary(&viewer.ok_or(DENIED)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_sequence_requires_every_ordinary_image() -> ResultOf<()> {
        let row = "imgs[1] = {\n'url': 'https://manga.line.me/first.jpg',\n};";
        let Images::Direct(urls) = ordinary(row)? else {
            return Err(BAD.into());
        };
        assert_eq!(urls, ["https://manga.line.me/first.jpg"]);
        for suffix in [
            "isPortal: true,",
            "portal_pages[0] = {",
            "imgs[2] = {",
            "imgs[3] = {",
            row,
        ] {
            assert!(ordinary(&format!("{row}\n{suffix}")).is_err());
        }
        Ok(())
    }
}
