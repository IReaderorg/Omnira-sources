use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const FILTERS: &[Select<'static>] = &[
    Select {
        id: "sort",
        label: "정렬",
        options: &[("인기순", "popular"), ("최신순", "latest")],
    },
    Select {
        id: "category",
        label: "분류",
        options: &[
            ("전체", ""),
            ("일반만화", "일반만화"),
            ("BL·GL", "BL·GL"),
            ("성인만화", "성인"),
        ],
    },
    Select {
        id: "genre",
        label: "장르",
        options: &[
            ("전체", ""),
            ("로맨스", "1"),
            ("판타지", "2"),
            ("액션", "3"),
            ("드라마", "4"),
            ("개그/코미디", "6"),
            ("로맨스판타지", "2739"),
            ("무협/사극", "2743"),
            ("성장물", "2753"),
            ("복수", "2754"),
            ("빙의", "2757"),
            ("달달물", "2771"),
            ("먼치킨", "2772"),
            ("소설원작", "2774"),
            ("왕족/귀족", "2777"),
            ("성장", "2874"),
            ("능력녀", "2902"),
            ("로맨틱코미디", "2903"),
            ("다정남", "2904"),
            ("능력남", "2905"),
            ("완결로맨스", "3266"),
        ],
    },
    Select {
        id: "platform",
        label: "플랫폼",
        options: &[
            ("전체", ""),
            ("카카오페이지", "kakao-page"),
            ("네이버", "naver"),
            ("레진코믹스", "lezhin"),
            ("리디", "ridi"),
            ("탑툰", "toptoon"),
            ("봄툰", "bomtoon"),
            ("미스터블루", "mrblue"),
            ("투믹스", "toomics"),
            ("피너툰", "peanutoon"),
            ("코미코", "comico"),
        ],
    },
    Select {
        id: "status",
        label: "상태",
        options: &[("전체", ""), ("연재중", "연재중"), ("완결", "완결")],
    },
    Select {
        id: "weekday",
        label: "요일",
        options: &[
            ("전체", ""),
            ("월", "월"),
            ("화", "화"),
            ("수", "수"),
            ("목", "목"),
            ("금", "금"),
            ("토", "토"),
            ("일", "일"),
        ],
    },
];

pub fn filters() -> Vec<FilterDef> {
    FILTERS.iter().map(Select::definition).collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("comics/").ok_or(DENIED)?).map(|_| ())
}

fn work(raw: &str) -> ResultOf<String> {
    let rest = raw
        .strip_prefix(SITE)
        .unwrap_or(raw)
        .strip_prefix("/comics/")
        .ok_or(DENIED)?;
    Ok(format!(
        "comics/{}",
        decimal(rest.split(['/', '?', '#']).next().ok_or(BAD)?)?
    ))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if q.starts_with(&format!("{SITE}/comics/")) {
        if n == 1 {
            let row = details(&work(q)?)?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: row.author,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let route = if !q.is_empty() {
        format!("search?q={}", encode(q))
    } else {
        let mut args = vec![];
        for def in FILTERS {
            let default = match def.id {
                "sort" if mode == "latest" => "latest",
                "sort" => "popular",
                _ => "",
            };
            let v = def.selected(filters)?.unwrap_or(default);
            if !v.is_empty() {
                args.push(format!("{}={}", def.id, encode(v)));
            }
        }
        format!("comics?{}", args.join("&"))
    };
    let doc = document(&format!("{SITE}/{route}&page={n}"))?;
    for a in doc.select("a.comic-link[href*='/comics/']:not([data-cover-ad])")? {
        let path = work(&a.attr("href").ok_or(BAD)?)?;
        let title = a.select_first("h3")?.ok_or(BAD)?.text();
        let src = a
            .select_first("img.cover-image")?
            .and_then(|el| el.attr("src"));
        books.push(book(&path, &title, src.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("nav[data-site-pagination] a[aria-label='다음 페이지']")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc
        .select_first("section[aria-labelledby=comic-title]")?
        .ok_or(BAD)?;
    let author = info
        .select("#comic-title + p a")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(", ");
    let tags = info
        .select("strong")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(" ");
    let status = [
        ("완결", "Completed"),
        ("연재중", "Ongoing"),
        ("휴재", "On hiatus"),
    ]
    .iter()
    .find_map(|(tag, status)| tags.contains(*tag).then(|| status.to_string()));
    let src = info
        .select_first("img[alt$='표지']")?
        .and_then(|el| el.attr("src"));
    Ok(BookDetails {
        key,
        title: info.select_first("#comic-title")?.ok_or(BAD)?.text(),
        cover_url: cover(src.as_deref()),
        author: (!author.is_empty()).then_some(author),
        genres: info
            .select("a[href*='/comics?category=']")?
            .iter()
            .map(Node::text)
            .collect(),
        description: info
            .select_first("[data-comic-description]")?
            .map(|el| el.text()),
        status,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let data = xhr_json(&format!("{SITE}/{path}/chapters?sort=latest&page={n}"))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])? {
        let id = row["id"].as_u64().ok_or(BAD)?;
        dates.push(
            row["date"]
                .as_str()
                .filter(|s| s.len() == 10)
                .map(|s| format!("{}T00:00:00+09:00", s.replace('.', "-")))
                .unwrap_or_default(),
        );
        chapters.push(chapter(
            path,
            &id.to_string(),
            required(&row["title"])?,
            None,
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: data["has_more"].as_bool().ok_or(BAD)?,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{path}/chapters/{}", decimal(id)?);
    let doc = document(&url)?;
    let mut urls = vec![];
    for el in doc.select("[data-reader-canvas] [data-reader-page] img[data-reader-image]")? {
        let src = el.attr("src").filter(|s| !s.trim().is_empty()).ok_or(BAD)?;
        urls.push(omnira_source_sdk::host::utilities::join(&url, src.trim())?);
    }
    Ok(Images::Direct(urls))
}
