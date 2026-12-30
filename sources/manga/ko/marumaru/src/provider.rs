use crate::{READER_API, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const MEDIA: Select<'static> = Select {
    id: "media",
    label: "종류",
    options: &[("웹툰", "WEBTOON"), ("만화", "MANHWA")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "상태",
    options: &[("전체", ""), ("완결", "COMPLETED")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[
        ("최신순", "LATEST"),
        ("신작순", "NEW"),
        ("북마크순", "BOOKMARK"),
        ("조회순", "VIEW"),
        ("평점순", "RATING"),
        ("화수순", "EPISODE"),
    ],
};
const FIELD: Select<'static> = Select {
    id: "field",
    label: "검색 대상",
    options: &[("제목", ""), ("작가", "author"), ("장르", "genre")],
};
const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "분류",
    options: &[
        ("전체", ""),
        ("일반", "blgl=false"),
        ("BL/GL", "blgl=true"),
        ("성인", "adult=true"),
    ],
};
const WEEKDAY: Select<'static> = Select {
    id: "weekday",
    label: "요일",
    options: &[
        ("전체", ""),
        ("월", "MON"),
        ("화", "TUE"),
        ("수", "WED"),
        ("목", "THU"),
        ("금", "FRI"),
        ("토", "SAT"),
        ("일", "SUN"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르",
    options: &[
        ("전체", ""),
        ("학원", "학원"),
        ("액션", "액션"),
        ("SF", "SF"),
        ("스토리", "스토리"),
        ("판타지", "판타지"),
        ("BL/백합", "BL/백합"),
        ("개그", "개그"),
        ("드라마", "드라마"),
        ("로맨스", "로맨스"),
        ("시대", "시대"),
        ("스포츠", "스포츠"),
        ("일상", "일상"),
        ("성인", "성인"),
        ("무협", "무협"),
        ("연애", "연애"),
        ("추리", "추리"),
        ("공포", "공포"),
        ("옴니버스", "옴니버스"),
        ("에피소드", "에피소드"),
        ("소년", "소년"),
        ("기타", "기타"),
        ("고수위", "고수위"),
        ("순정", "순정"),
        ("러브코미디", "러브코미디"),
        ("17", "17"),
        ("라노벨", "라노벨"),
        ("백합", "백합"),
        ("이세계", "이세계"),
        ("스릴러", "스릴러"),
        ("애니화", "애니화"),
        ("전생", "전생"),
        ("TS", "TS"),
        ("먹방", "먹방"),
        ("붕탁", "붕탁"),
        ("게임", "게임"),
        ("호러", "호러"),
        ("음악", "음악"),
        ("BL", "BL"),
    ],
};
const PLATFORM: Select<'static> = Select {
    id: "platform",
    label: "플랫폼",
    options: &[
        ("전체", ""),
        ("네이버", "네이버"),
        ("카카오", "카카오"),
        ("레진", "레진"),
        ("투믹스", "투믹스"),
        ("탑툰", "탑툰"),
        ("코미카", "코미카"),
        ("배틀코믹스", "배틀코믹스"),
        ("케이툰", "케이툰"),
        ("애니툰", "애니툰"),
        ("피너툰", "피너툰"),
        ("봄툰", "봄툰"),
        ("코미코", "코미코"),
        ("리디북스", "리디북스"),
        ("기타", "기타"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        MEDIA.definition(),
        STATUS.definition(),
        SORT.definition(),
        FIELD.definition(),
        CATEGORY.definition(),
        WEEKDAY.definition(),
        GENRE.definition(),
        PLATFORM.definition(),
    ]
}

fn id(path: &str) -> ResultOf<&str> {
    let (media, id) = path.split_once('/').ok_or(DENIED)?;
    if !matches!(media, "webtoon" | "manhwa") {
        return Err(DENIED.into());
    }
    decimal(id)
}

pub fn validate(path: &str) -> ResultOf<()> {
    id(path).map(|_| ())
}

fn route(row: &Value) -> ResultOf<String> {
    let media = required(&row["mediaType"])?;
    if !matches!(media, "WEBTOON" | "MANHWA") {
        return Err(UNSUPPORTED.into());
    }
    Ok(format!(
        "{}/{}",
        media.to_lowercase(),
        row["id"].as_u64().ok_or(BAD)?
    ))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let (kind, rest) = raw.split_once('/').ok_or(DENIED)?;
        if !matches!(kind, "webtoon" | "manhwa" | "work") {
            return Err(DENIED.into());
        }
        return Ok(one_book(lookup(decimal(
            rest.split(['/', '?', '#']).next().ok_or(BAD)?,
        )?)?));
    }
    let filters = if mode == "search" { filters } else { &[] };
    let media = MEDIA.selected(filters)?.unwrap_or("WEBTOON");
    let sort = if mode == "popular" {
        "VIEW"
    } else {
        SORT.selected(filters)?.unwrap_or("LATEST")
    };
    let completed = STATUS.selected(filters)? == Some("COMPLETED");
    let p = n - 1;
    let url = if q.is_empty() {
        let mut args = vec![format!("mediaType={media}&sort={sort}")];
        if completed {
            args.push("completed=true".into());
        }
        if let Some(param) = CATEGORY.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(param.to_owned());
        }
        for choice in [WEEKDAY, GENRE, PLATFORM] {
            if let Some(value) = choice.selected(filters)?.filter(|s| !s.is_empty()) {
                args.push(format!("{}={}", choice.id, encode(value)));
            }
        }
        format!("{SITE}/api/works?{}&page={p}&size=30", args.join("&"))
    } else {
        let mut args = vec![format!("q={}&page={p}&media={media}", encode(q))];
        if completed {
            args.push("status=COMPLETED".into());
        }
        if let Some(field) = FIELD.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("field={field}"));
        }
        let sort = if matches!(sort, "LATEST" | "BOOKMARK" | "VIEW" | "EPISODE") {
            sort
        } else {
            "LATEST"
        };
        format!("{SITE}/api/search?{}&sort={sort}", args.join("&"))
    };
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&data["items"])? {
        if matches!(row["mediaType"].as_str(), Some("WEBTOON" | "MANHWA")) {
            books.push(book(
                &route(row)?,
                required(&row["title"])?,
                row["coverUrl"].as_str(),
            )?);
        }
    }
    let page = data["page"].as_u64().ok_or(BAD)?;
    let size = data["size"].as_u64().ok_or(BAD)?;
    let more = page.saturating_add(1).saturating_mul(size) < data["total"].as_u64().ok_or(BAD)?;
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn lookup(id: &str) -> ResultOf<BookDetails> {
    let data = xhr_json(&format!("{SITE}/api/works/{id}"))?;
    let row = &data["work"];
    let path = route(row)?;
    if path.split_once('/').map(|p| p.1) != Some(id) {
        return Err(BAD.into());
    }
    let mut names = vec![];
    for value in [&row["author"], &data["illustrator"]] {
        for name in value
            .as_str()
            .unwrap_or_default()
            .split([',', '/'])
            .map(str::trim)
        {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let info: Vec<_> = [row["platform"].as_str(), data["synopsis"].as_str()]
        .into_iter()
        .flatten()
        .collect();
    let mut genres = vec![];
    for genre in row["genres"]
        .as_str()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
    {
        if !genre.is_empty() && !genres.iter().any(|s| s == genre) {
            genres.push(genre.to_owned());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: (!names.is_empty()).then(|| names.join(", ")),
        genres,
        description: (!info.is_empty()).then(|| info.join("\n\n")),
        cover_url: cover(row["coverUrl"].as_str()),
        status: row["status"].as_str().map(str::to_owned),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    lookup(id(path)?)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n == 1 {
        let data = xhr_json(&format!("{READER_API}/works/{}", id(path)?))?;
        for row in array(&data["episodes"])? {
            if row["ready"] != true {
                continue;
            }
            let number = row["number"].as_f64().ok_or(BAD)? as f32;
            dates.push(row["published_at"].as_str().unwrap_or_default().to_owned());
            let mut title = row["title"]
                .as_str()
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if title.is_empty() {
                title = format!("{number}화");
            }
            chapters.push(chapter(
                path,
                &row["id"].as_u64().ok_or(BAD)?.to_string(),
                &title,
                Some(number),
            )?);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, part: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!("{READER_API}/episodes/{}", decimal(part)?))?;
    let mut urls = vec![];
    for row in array(&data["item"]["body"])? {
        if row["kind"] == "image"
            && let Some(src) = row["url"].as_str()
        {
            let src = src.trim();
            if !src.starts_with("https://") && !src.starts_with("//") {
                return Err(DENIED.into());
            }
            urls.push(image(SITE, src)?);
        }
    }
    // Notices can replace the entire body while a series is processing.
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
