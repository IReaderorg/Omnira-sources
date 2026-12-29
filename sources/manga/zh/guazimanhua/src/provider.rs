use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CID: Select<'static> = Select {
    id: "cid",
    label: "分类",
    options: &[
        ("全部", "0"),
        ("耽美", "41"),
        ("恋爱", "9"),
        ("校园", "29"),
        ("霸总", "5"),
        ("都市", "42"),
        ("穿越", "8"),
        ("古风", "23"),
        ("玄幻", "25"),
        ("奇幻", "31"),
        ("科幻", "22"),
        ("灵异", "21"),
        ("动作", "54"),
        ("悬疑", "11"),
        ("冒险", "30"),
        ("搞笑", "15"),
        ("热血", "13"),
        ("恐怖", "14"),
        ("系统", "148"),
        ("逆袭", "97"),
        ("脑洞", "55"),
        ("复仇", "61"),
        ("真人", "17"),
        ("其它", "27"),
    ],
};
const CITY: Select<'static> = Select {
    id: "city",
    label: "地区",
    options: &[
        ("全部", "0"),
        ("大陆", "42"),
        ("欧美", "43"),
        ("港台", "77"),
        ("日韩", "78"),
        ("国漫", "338"),
    ],
};
const AUDIENCE: Select<'static> = Select {
    id: "audience",
    label: "受众",
    options: &[("全部", "0"), ("男频", "1"), ("女频", "2")],
};
const IS_END: Select<'static> = Select {
    id: "is_end",
    label: "进度",
    options: &[("全部", "0"), ("连载中", "2"), ("已完结", "1")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[
        ("人气", "hits"),
        ("今日热门", "daily"),
        ("更新", "update"),
        ("评分", "score"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        CID.definition(),
        CITY.definition(),
        AUDIENCE.definition(),
        IS_END.definition(),
        SORT.definition(),
    ]
}

fn route(raw: &str, prefix: &str) -> ResultOf<String> {
    let url = image(SITE, raw)?;
    let path = url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    let args = path.strip_prefix(prefix).ok_or(DENIED)?;
    if args.is_empty()
        || args.len() > 256
        || !args.split('&').all(|arg| {
            arg.split_once('=').is_some_and(|(k, v)| {
                !k.is_empty()
                    && !v.is_empty()
                    && k.bytes()
                        .chain(v.bytes())
                        .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
            })
        })
    {
        return Err(DENIED.into());
    }
    Ok(path.into())
}

pub fn validate(path: &str) -> ResultOf<()> {
    if route(path, "comic.php?")? == path {
        return Ok(());
    }
    Err(DENIED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/comic.php?")) {
        return Ok(one_book(details(&route(q, "comic.php?")?)?));
    }
    let mut parts = vec![];
    let mut sort = if mode == "latest" { "update" } else { "hits" };
    if mode == "search" {
        if !q.is_empty() {
            parts.push(format!("keyword={}", encode(q)));
        }
        for item in [CID, CITY, AUDIENCE, IS_END] {
            if let Some(value) = item.selected(filters)?.filter(|s| *s != "0") {
                parts.push(format!("{}={value}", item.id));
            }
        }
        sort = SORT.selected(filters)?.unwrap_or("hits");
    }
    parts.push(format!("sort={sort}&page={n}"));
    let doc = document(&format!("{SITE}/category.php?{}", parts.join("&")))?;
    let mut books = vec![];
    for card in doc.select("article.card")? {
        let path = route(
            &attr(&card, "a.cover-wrap", "href")?.ok_or(BAD)?,
            "comic.php?",
        )?;
        let title = field(&card, "h3 a")?.ok_or(BAD)?;
        let mut row = book(&path, &title, attr(&card, "img.cover", "src")?.as_deref())?;
        row.author =
            field(&card, "div.meta")?.map(|s| s.split(" · ").next().unwrap_or_default().to_owned());
        books.push(row);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select("nav.pager a")?.iter().any(|a| a.text() == ">"),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for row in doc.select("div.cinema-strip > div")? {
        if field(&row, "span")?.as_deref() == Some("作者") {
            author = field(&row, "b")?;
            break;
        }
    }
    let tags = field(&doc, "p.mobile-comic-tags")?.unwrap_or_default();
    let meta = field(&doc, "p.mobile-comic-meta")?.unwrap_or_default();
    Ok(BookDetails {
        key,
        title: field(&doc, "div.mobile-comic-title")?.ok_or(BAD)?,
        author,
        cover_url: cover(attr(&doc, "img.mobile-comic-cover", "src")?.as_deref()),
        description: field(&doc, "p.mobile-comic-desc")?,
        genres: tags
            .split('/')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        status: ["完结", "连载"]
            .iter()
            .find(|s| meta.contains(**s))
            .map(|s| s.to_string()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc.select("section.mobile-comic-all-chapters div.mobile-chapter-grid a")? {
            let id = route(&a.attr("href").ok_or(BAD)?, "chapter.php?")?;
            chapters.push(chapter(path, &id, &a.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("section[data-reader-images] img")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
