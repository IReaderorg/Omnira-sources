use crate::{ALIASES, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TAG: Select<'static> = Select {
    id: "tag",
    label: "题材",
    options: &[
        ("全部", "全部"),
        ("青春", "青春"),
        ("性感", "性感"),
        ("长腿", "长腿"),
        ("多人", "多人"),
        ("御姐", "御姐"),
        ("巨乳", "巨乳"),
        ("新婚", "新婚"),
        ("媳妇", "媳妇"),
        ("暧昧", "暧昧"),
        ("清纯", "清纯"),
        ("调教", "调教"),
        ("少妇", "少妇"),
        ("风骚", "风骚"),
        ("同居", "同居"),
        ("淫乱", "淫乱"),
        ("好友", "好友"),
        ("女神", "女神"),
        ("诱惑", "诱惑"),
        ("偷情", "偷情"),
        ("出轨", "出轨"),
        ("正妹", "正妹"),
        ("家教", "家教"),
    ],
};
const AREA: Select<'static> = Select {
    id: "area",
    label: "地区",
    options: &[("全部", "-1"), ("韩国", "1"), ("日本", "2"), ("台湾", "3")],
};
const END: Select<'static> = Select {
    id: "end",
    label: "进度",
    options: &[("全部", "-1"), ("连载", "0"), ("完结", "1")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![TAG.definition(), AREA.definition(), END.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "book/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(page) = linked_series(q, ALIASES, "book/", "a.comic-name")? {
        return Ok(page);
    }
    let mut books = vec![];
    let url = match mode {
        "popular" if n > 1 => {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        "popular" => format!("{SITE}/rank"),
        "latest" => format!("{SITE}/update?page={n}"),
        _ if !q.is_empty() => format!("{SITE}/search?keyword={}", encode(q)),
        _ => {
            let tag = encode(TAG.selected(filters)?.unwrap_or("全部"));
            let area = AREA.selected(filters)?.unwrap_or("-1");
            let end = END.selected(filters)?.unwrap_or("-1");
            format!("{SITE}/booklist?page={n}&tag={tag}&area={area}&end={end}")
        }
    };
    let doc = document(&url)?;
    let (cards, selector) = if mode == "popular" {
        let mut section = None;
        for row in doc.select(".mh-list.col3.top-cat > li")? {
            if row
                .select(".title")?
                .iter()
                .any(|s| s.text().contains("总榜"))
            {
                section = Some(row);
                break;
            }
        }
        (
            section.ok_or(BAD)?.select(".mh-item, .mh-itme-top")?,
            "h2.title a",
        )
    } else {
        (doc.select(".mh-item")?, ".title a")
    };
    for card in cards {
        let Some(a) = card.select_first(selector)? else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        let style = attr(&card, ".mh-cover", "style")?.unwrap_or_default();
        let src = style
            .split_once("url(")
            .and_then(|(_, tail)| tail.split_once(')'))
            .map(|(s, _)| s.trim_matches(['\'', '"']));
        books.push(book(&path, &a.text(), src)?);
    }
    let more = mode != "popular" && q.is_empty() && doc.select_first("a#nextPage")?.is_some();
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first(".banner_detail_form .info")?.ok_or(BAD)?;
    let title = field(&info, "h1")?.ok_or(BAD)?;
    let mut authors = vec![];
    let mut lines = vec![];
    lines.extend(field(&info, ".content")?);
    for subtitle in info.select(".subtitle")? {
        let text = subtitle.text();
        let Some((label, value)) = text.split_once('：') else {
            continue;
        };
        if label.contains("作者") {
            authors.extend(
                value
                    .split('&')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
            );
        } else if label.contains("别名") && value.trim() != title {
            lines.push(value.trim().to_owned());
        }
    }
    let mut genres = vec![];
    let mut status = None;
    for row in info.select(".tip span.block")? {
        let label = row.text();
        if label.contains("地区") || label.contains("标签") {
            genres.extend(row.select("a")?.iter().map(Node::text));
        } else if label.contains("状态") {
            status = field(&row, "span")?;
        }
    }
    Ok(BookDetails {
        key,
        title,
        genres,
        status,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url: cover(attr(&doc, ".banner_detail_form .cover img", "src")?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc.select("#detail-list-select li a")?.iter().rev() {
            let route = href(a)?;
            work_path(&route, "chapter/")?;
            chapters.push(chapter(path, &route, &a.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".comicpage img", &["data-original", "src"], false)
}
