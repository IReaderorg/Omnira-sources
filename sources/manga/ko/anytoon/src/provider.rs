//! Anytoon.kt, Dto.kt and Filters.kt. Anonymous, non-adult free sample only.
//! A free flag on a later episode still requires a member account.
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const LIST: Select<'static> = Select {
    id: "list",
    label: "목록",
    options: &[
        ("실시간 랭킹", "top/list?sort=realtime"),
        ("주간 랭킹", "top/list?sort=weekly"),
        ("월간 랭킹", "top/list?sort=monthly"),
        ("최신", "all/by-day?sort=latest"),
        ("오리지널", "original/list?sort=popular"),
        ("만화 인기", "comics/list?sort=hot"),
        ("만화 최신", "comics/list?sort=latest"),
        ("신작", "all/series?day=NEW"),
        ("월", "all/series?day=MON"),
        ("화", "all/series?day=TUE"),
        ("수", "all/series?day=WED"),
        ("목", "all/series?day=THU"),
        ("금", "all/series?day=FRI"),
        ("토", "all/series?day=SAT"),
        ("일", "all/series?day=SUN"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르 (신작, 요일 제외)",
    options: &[
        ("전체", "ALL"),
        ("로맨스", "ROMANCE"),
        ("로판", "ROFAN"),
        ("BL", "BL"),
        ("드라마", "DRAMA"),
        ("남성", "MEN"),
        ("판타지", "FANTASY"),
        ("스릴러", "THRILLER"),
    ],
};
const COMPLETED: Select<'static> = Select {
    id: "completed",
    label: "완결만 보기 (랭킹, 최신)",
    options: &[("전체", ""), ("완결", "&completedOnly=true")],
};
pub fn filters() -> Vec<FilterDef> {
    vec![
        LIST.definition(),
        GENRE.definition(),
        COMPLETED.definition(),
    ]
}

// "episode" is the regional reader's part separator. Keep it out of the work key.
fn series_id(path: &str) -> ResultOf<&str> {
    decimal(path.strip_prefix("webtoon/").ok_or(DENIED)?)
}
pub fn validate(path: &str) -> ResultOf<()> {
    series_id(path).map(|_| ())
}
fn api(route: &str) -> ResultOf<Value> {
    let mut response = xhr_json(&format!("{SITE}/api/{route}"))?;
    if matches!(response["cdMsg"].as_i64(), Some(4001 | 8000)) || response["data"].is_null() {
        return Err(DENIED.into());
    }
    Ok(response["data"].take())
}
pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let path = local_path(q)?;
        let parts = path.trim_end_matches('/').split('/').collect::<Vec<_>>();
        let id = match parts.as_slice() {
            ["webtoon", "episode", id] | ["webtoon", id] => decimal(id)?,
            ["webtoon", "view", id, part] => {
                decimal(part)?;
                decimal(id)?
            }
            _ => return Err(DENIED.into()),
        };
        return Ok(one_book(details(&format!("webtoon/{id}"))?));
    }
    let routes = if q.is_empty() {
        let list = LIST.selected(filters)?.unwrap_or(if mode == "latest" {
            "all/by-day?sort=latest"
        } else {
            "top/list?sort=realtime"
        });
        let genre = GENRE.selected(filters)?.unwrap_or("ALL");
        let end = COMPLETED.selected(filters)?.unwrap_or("");
        vec![format!(
            "webtoons/{list}&genre={genre}{end}&ageType=N&page={}&size=100",
            n - 1
        )]
    } else {
        ["webtoon", "comic"]
            .into_iter()
            .map(|kind| {
                format!(
                    "search?keyword={}&type={kind}&ageType=N&page={n}&size=100",
                    encode(q)
                )
            })
            .collect()
    };
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut more = false;
    for route in routes {
        let data = api(&route)?;
        more |= if q.is_empty() {
            data["hasNext"].as_bool().ok_or(BAD)?
        } else {
            if data["currentPage"] != n {
                return Err(BAD.into());
            }
            data["totalPage"].as_u64().ok_or(BAD)? > u64::from(n)
        };
        let rows = array(&data["items"])?;
        if rows.len() > 100 {
            return Err(LIMIT.into());
        }
        for item in rows {
            if item.get("adultTeaser").is_some_and(|v| v != false) {
                continue;
            }
            let number = item
                .get("webtoonId")
                .unwrap_or(&item["contentId"])
                .as_u64()
                .ok_or(BAD)?;
            let path = format!("webtoon/{number}");
            validate(&path)?;
            if seen.insert(number) {
                books.push(book(
                    &path,
                    required(&item["title"])?,
                    item["thumbnailUrl"].as_str(),
                )?)
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}
fn series(path: &str) -> ResultOf<Value> {
    let id = series_id(path)?;
    let data = api(&format!("webtoons/{id}"))?;
    if data["isAdult"] != false || data["webtoonId"].as_u64().ok_or(BAD)?.to_string() != id {
        return Err(DENIED.into());
    }
    Ok(data)
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let mut genres = vec![];
    for key in ["genres", "keywords"] {
        if let Some(values) = row[key].as_array() {
            for val in values {
                let tag = required(val)?.to_owned();
                if !genres.contains(&tag) {
                    genres.push(tag)
                }
                if genres.len() > 128 {
                    return Err(LIMIT.into());
                }
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: row["author"].as_str().map(str::to_owned),
        cover_url: cover(row["coverImageUrl"].as_str()),
        genres,
        description: row["synopsis"].as_str().map(str::to_owned),
        status: row["isCompleted"].as_bool().map(|done| {
            if done {
                "Completed".into()
            } else {
                "Ongoing".into()
            }
        }),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut chapters = vec![];
    if n == 1 {
        let row = series(path)?;
        let title = required(&row["title"])?;
        publication = Publication::titled(title);
        let first = row["firstEpisodeId"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(DENIED)?;
        for page in 0..8 {
            let data = api(&format!(
                "webtoons/{}/episodes?page={page}&size=100",
                series_id(path)?
            ))?;
            let rows = array(&data)?;
            if rows.len() > 100 {
                return Err(LIMIT.into());
            }
            let mut hits = rows.iter().filter(|item| item["episodeId"] == first);
            if let Some(ep) = hits.next() {
                if hits.next().is_some() {
                    return Err(BAD.into());
                }
                if ep["isFree"] != true {
                    break;
                }
                let label = required(&ep["episodeLabel"])?;
                let number = label.strip_suffix('화').and_then(|s| s.parse::<u32>().ok());
                let name = match required(&ep["title"]).ok() {
                    Some(s)
                        if s != title && number.is_some_and(|n| !s.contains(&n.to_string())) =>
                    {
                        format!("{label} {s}")
                    }
                    Some(s) if s != title => s.to_owned(),
                    _ => label.to_owned(),
                };
                chapters.push(chapter(
                    path,
                    decimal(&first.to_string())?,
                    &name,
                    number.map(|n| n as f32),
                )?);
                if let Some(date) = ep["regDate"].as_str().filter(|s| {
                    s.len() == 8
                        && s.is_ascii()
                        && s.as_bytes()[2] == b'.'
                        && s.as_bytes()[5] == b'.'
                }) {
                    upload_dates(
                        &mut chapters,
                        &[format!("20{}T00:00:00+09:00", date.replace('.', "-"))],
                    );
                }
                break;
            }
            if rows.len() < 100 {
                break;
            }
            if page == 7 {
                return Err(LIMIT.into());
            }
        }
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}
pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    // Membership was checked against firstEpisodeId and isFree. No viewer route.
    let data = api(&format!("webtoons/{}/first-episode", series_id(path)?))?;
    let doc = Node::parse(required(&data["htmlBody"]).map_err(|_| DENIED)?)?;
    let mut urls = vec![];
    for img in doc.select("img")? {
        urls.push(image(SITE, img.attr("src").ok_or(BAD)?.trim())?)
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
