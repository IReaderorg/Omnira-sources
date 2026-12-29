use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[
        ("Truyện mới", "15"),
        ("Top all", "10"),
        ("Top tháng", "11"),
        ("Top tuần", "12"),
        ("Top ngày", "13"),
        ("Theo dõi", "20"),
        ("Bình luận", "25"),
        ("Số chapter", "30"),
        ("Top Follow", "19"),
    ],
};
const MINCHAPTER: Select<'static> = Select {
    id: "minchapter",
    label: "Số lượng chapter",
    options: &[
        (">= 0 chapters", "0"),
        (">= 5 chapters", "5"),
        (">= 10 chapters", "10"),
        (">= 20 chapters", "20"),
        (">= 30 chapters", "30"),
        (">= 50 chapters", "50"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        MINCHAPTER.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể loại".into(),
        },
        FilterDef::Text {
            id: "notgenres".into(),
            label: "Loại trừ".into(),
        },
        FilterDef::Text {
            id: "contain".into(),
            label: "Tên thể loại có chứa".into(),
        },
    ]
}

fn source(doc: &Node, selector: &str) -> ResultOf<Option<String>> {
    for name in ["data-original", "data-src", "src"] {
        if let Some(url) = attr(doc, selector, name)? {
            return Ok(Some(url));
        }
    }
    Ok(None)
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-hentai/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen-hentai/")) {
        let path = format!(
            "truyen-hentai/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = match mode {
        "popular" => format!("{SITE}/tim-truyen-nang-cao?sort=10&page={n}"),
        "latest" => format!("{SITE}/?page={n}"),
        _ if !q.trim().is_empty() => format!("{SITE}/tim-truyen?keyword={}&page={n}", encode(q)),
        _ => {
            let mut args = vec![];
            for key in ["genres", "notgenres"] {
                for value in filter_text(filters, key)
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    args.push(format!("{key}={}", encode(value)));
                }
            }
            args.push(format!("sort={}", SORT.selected(filters)?.unwrap_or("15")));
            args.push(format!(
                "minchapter={}",
                MINCHAPTER.selected(filters)?.unwrap_or("0")
            ));
            args.push(format!(
                "contain={}",
                encode(filter_text(filters, "contain"))
            ));
            format!("{SITE}/tim-truyen-nang-cao?{}&page={n}", args.join("&"))
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".items .item")? {
        let link = card
            .select_first("h3 a")?
            .or(card.select_first("a.jtip")?)
            .or(card.select_first(".image a")?)
            .ok_or(BAD)?;
        let path = href(&link)?;
        validate(&path)?;
        let title = link
            .attr("title")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| link.text());
        books.push(book(&path, &title, source(&card, "img")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("ul.pagination li:last-child:not(.disabled) a")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let summary = doc
        .select(".detail-content")?
        .iter()
        .map(|node| node.text())
        .collect::<Vec<_>>()
        .join("\n");
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.title-detail")?.ok_or(BAD)?,
        author: field(&doc, "li.author .col-xs-8")?,
        genres: doc
            .select("li.kind .col-xs-8 a")?
            .iter()
            .map(|a| a.text())
            .collect(),
        status: field(&doc, "li.status .col-xs-8")?,
        description: (!summary.is_empty()).then_some(summary),
        cover_url: cover(source(&doc, ".detail-info .col-image img")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(
        path,
        n,
        "#nt_listchapter.list-chapter ul li.row div.chapter a",
        |a| Ok(a.text()),
    )
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut nodes = doc.select(".reading-detail img, .page-chapter img")?;
    if nodes.is_empty() {
        nodes = doc.select(".chapter-content img")?;
    }
    let mut urls = vec![];
    for node in nodes {
        let src = node
            .attr("data-original")
            .or_else(|| node.attr("data-src"))
            .or_else(|| node.attr("src"))
            .ok_or(BAD)?;
        if src.starts_with("https://external-content.duckduckgo.com/iu/") {
            return Err(UNSUPPORTED.into());
        }
        urls.push(image(SITE, &src)?);
    }
    Ok(Images::Direct(urls))
}
