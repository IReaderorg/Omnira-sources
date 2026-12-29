use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const LIST: Select<'static> = Select {
    id: "list",
    label: "List",
    options: &[
        ("日間ランキング", "/articles/rank?t=daily"),
        ("週間ランキング", "/articles/rank?t=weekly"),
        ("月間ランキング", "/articles/rank?t=monthly"),
        ("全期間ランキング", "/articles/rank?t=all_time"),
        ("アーティストCG", "/categories/1"),
        ("エロ同人誌", "/categories/2"),
        ("エロ漫画", "/categories/4"),
        ("画像集", "/categories/6"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("新着順", ""), ("人気順", "popular")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![LIST.definition(), SORT.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("articles/").ok_or(DENIED)?).map(|_| ())
}

fn viewer_id(raw: &str) -> ResultOf<&str> {
    let source = raw.strip_prefix(SITE).unwrap_or(raw);
    let args = source.strip_prefix("/viewer?").ok_or(DENIED)?;
    decimal(
        args.split('&')
            .find_map(|arg| arg.strip_prefix("articleId="))
            .ok_or(DENIED)?,
    )
}

fn add(url: &mut String, arg: &str) {
    url.push(if url.contains('?') { '&' } else { '?' });
    url.push_str(arg);
}

fn listing(mut url: String, n: u32) -> ResultOf<BookPage> {
    if n > 10_000 {
        return Err(LIMIT.into());
    }
    if n > 1 {
        add(&mut url, &format!("page={n}"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for a in doc.select("div.container:has(> h1) a.group")? {
        let path = href(&a)?;
        validate(&path)?;
        let title = attr(&a, "div[title]", "title")?.ok_or(BAD)?;
        books.push(book(&path, &title, attr(&a, "img", "src")?.as_deref())?);
    }
    let more = !books.is_empty() && doc.select_first("a[aria-label='next page']")?.is_some();
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q.strip_prefix(&format!("{SITE}/")) {
        let (path, args) = link.split_once('?').unwrap_or((link, ""));
        if path == "viewer" {
            return Ok(one_book(details(&format!("articles/{}", viewer_id(q)?))?));
        }
        let (kind, id) = path.split_once('/').unwrap_or((path, ""));
        match kind {
            "articles" if !matches!(id, "rank" | "search") => {
                validate(path)?;
                return Ok(one_book(details(path)?));
            }
            "categories" | "tags" | "parodies" | "characters" | "artists" | "groups"
            | "languages" => {
                decimal(id)?;
            }
            "articles" | "" => {}
            _ => return Err(DENIED.into()),
        }
        let mut url = format!("{SITE}/{path}");
        let mut page = n;
        for arg in args.split('&').filter(|s| !s.is_empty()) {
            let (key, value) = arg.split_once('=').ok_or(DENIED)?;
            match key {
                "page" => {
                    page = (n - 1)
                        .checked_add(value.parse::<u32>().map_err(|_| BAD)?)
                        .ok_or(LIMIT)?
                }
                "t" | "type" | "keyword" => add(&mut url, arg),
                _ => return Err(UNSUPPORTED.into()),
            }
        }
        return listing(url, page);
    }
    let mut url = if mode == "latest" {
        format!("{SITE}/")
    } else if q.is_empty() {
        format!(
            "{SITE}{}",
            LIST.selected(filters)?.unwrap_or("/articles/rank?t=daily")
        )
    } else {
        format!("{SITE}/articles/search?keyword={}", encode(q))
    };
    if mode == "search"
        && !url.starts_with(&format!("{SITE}/articles/rank"))
        && SORT.selected(filters)? == Some("popular")
    {
        add(&mut url, "type=popular");
    }
    listing(url, n)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first("#article-details")?.ok_or(BAD)?;
    let names = |kind: &str| -> ResultOf<Vec<String>> {
        let selector = format!("#article-tag-information a[href^='/{kind}/']");
        Ok(info.select(&selector)?.iter().map(Node::text).collect())
    };
    let mut authors = names("groups")?;
    if authors.is_empty() {
        authors = names("artists")?;
    }
    let mut genres = names("categories")?;
    genres.extend(names("tags")?);
    let count = doc.select("a[href^='/viewer'] > div[role='button']")?.len();
    let mut description = vec![format!("{count}ページ")];
    for (kind, label) in [("parodies", "原作"), ("characters", "キャラクター")] {
        let list = names(kind)?;
        if !list.is_empty() {
            description.push(format!("{label}：{}", list.join("、")));
        }
    }
    Ok(BookDetails {
        key,
        title: field(&info, "h1")?.ok_or(BAD)?,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: Some(description.join("\n")),
        status: Some("Completed".into()),
        cover_url: cover(attr(&info, "img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let raw = attr(&doc, "#article-details a[href^='/viewer']", "href")?.ok_or(BAD)?;
    if path.strip_prefix("articles/") != Some(viewer_id(&raw)?) {
        return Err(DENIED.into());
    }
    Ok(ChapterPage {
        chapters: vec![chapter(path, "viewer", "Chapter", None)?],
        has_next_page: false,
    })
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    let id = decimal(path.strip_prefix("articles/").ok_or(DENIED)?)?;
    let doc = document(&format!("{SITE}/viewer?articleId={id}"))?;
    let list = crate::next::props(&doc, |v| v["slides"].is_array())?;
    let mut urls = vec![];
    for slide in array(&list["slides"])? {
        urls.push(image(SITE, required(&slide["src"])?)?);
    }
    Ok(Images::Direct(urls))
}
