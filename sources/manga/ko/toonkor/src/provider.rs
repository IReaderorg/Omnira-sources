//! Keiyoushi Toonkor.kt and Filters.kt. Use only the declared front site and
//! the host's normal user agent. Never switch domains or evaluate a script.
use crate::{SITE, reader::*, text64};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("Webtoons", "웹툰"),
        ("Manga", "단행본"),
        ("Hentai", "망가"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[("All", "연재"), ("Completed", "완결")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("Latest", ""), ("Popular", "인기"), ("Title", "제목")],
};
pub fn filters() -> Vec<FilterDef> {
    vec![TYPE.definition(), STATUS.definition(), SORT.definition()]
}

fn route(raw: &str) -> ResultOf<String> {
    let path = local_path(raw)?;
    let name = decode_query_value(&path)?;
    if name.is_empty() || name.starts_with('.') || name.contains('/') || name.contains('\\') {
        return Err(DENIED.into());
    }
    Ok(encode(&name))
}
pub fn validate(path: &str) -> ResultOf<()> {
    if route(path)? != path || path.ends_with(".html") {
        return Err(DENIED.into());
    }
    Ok(())
}

fn visible(path: &str) -> ResultOf<Node> {
    let doc = document(&format!("{SITE}/{path}"))?;
    if doc
        .select_first("form[action*='login_check'], .access-denied, .content-warning")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n > 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if q.contains("://") {
        let mut path = route(q)?;
        if path.ends_with(".html") {
            let doc = visible(&path)?;
            path = route(&attr(&doc, "a.tkbn-list", "href")?.ok_or(BAD)?)?;
        }
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let path = if !q.is_empty() {
        format!(
            "bbs/search.php?sfl=wr_subject%7C%7Cwr_content&stx={}",
            encode(q)
        )
    } else {
        let kind = TYPE.selected(filters)?.unwrap_or("웹툰");
        let state = STATUS.selected(filters)?.unwrap_or("연재");
        let sort = SORT
            .selected(filters)?
            .unwrap_or(if mode == "popular" { "인기" } else { "" });
        let mut path = format!("{}/{}", encode(kind), encode(state));
        if !sort.is_empty() {
            path.push_str(&format!("?fil={}", encode(sort)))
        }
        path
    };
    let doc = visible(&path)?;
    for card in doc.select("div.section-item-inner")? {
        let Some(a) = card.select_first("div.section-item-title a")? else {
            continue;
        };
        let Some(title) = field(&a, "h3")? else {
            continue;
        };
        let path = route(&a.attr("href").ok_or(BAD)?)?;
        validate(&path)?;
        books.push(book(&path, &title, attr(&card, "img", "src")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = visible(path)?;
    let table = doc.select_first("table.bt_view1")?.ok_or(BAD)?;
    let mut author = None;
    let mut genres = vec![];
    for item in table
        .select("span.bt_label")?
        .into_iter()
        .zip(table.select("span.bt_label + span.bt_data")?)
    {
        let text = item.1.text();
        match item.0.text().trim() {
            "작가" => author = Some(text),
            "장르" => genres = text.split('/').map(|v| v.trim().to_owned()).collect(),
            _ => {}
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&table, "td.bt_title")?.ok_or(BAD)?,
        author,
        genres,
        status: None,
        description: field(&table, "td.bt_over")?,
        cover_url: cover(attr(&table, "td.bt_thumb img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut publication = Publication::default();
    if n == 1 {
        let doc = visible(path)?;
        publication.title = field(&doc, "table.bt_view1 td.bt_title")?;
        // Keep each cell in its table context. Parsing an isolated <tr>
        // fragment as a document drops the data-role attribute.
        let table = doc.select_first("table.web_list")?.ok_or(UNSUPPORTED)?;
        let columns = [
            ("td.content__title", "data-role"),
            ("td.content__title a.tk-eplnk", "aria-label"),
            ("td.episode__index", ""),
        ];
        for row in omnira_source_sdk::host::utilities::html_rows(
            &table.outer_html(),
            "table.web_list tr",
            &columns,
            4096,
        )? {
            let [Some(link), Some(title), date] = row.as_slice() else {
                continue;
            };
            let id = route(link)?;
            if !id.ends_with(".html") {
                return Err(DENIED.into());
            }
            chapters.push(chapter(path, &id, title, None)?);
            dates.push(
                date.as_ref()
                    .map(|s| format!("{s}T00:00:00+09:00"))
                    .unwrap_or_default(),
            );
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = visible(id)?;
    if let Some(back) = attr(&doc, "a.tkbn-list", "href")?
        && route(&back)? != path
    {
        return Err(DENIED.into());
    }
    for script in doc.select("script")? {
        let text = script.outer_html();
        for (pos, _) in text.match_indices("toon_img") {
            if text[..pos].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let Some((literal, tail)) = text[pos + 8..]
                .trim_start()
                .strip_prefix('=')
                .and_then(|v| v.trim_start().strip_prefix('\''))
                .and_then(|v| v.split_once('\''))
            else {
                continue;
            };
            if !tail.trim_start().starts_with([';', '<']) {
                return Err(UNSUPPORTED.into());
            }
            let markup = Node::parse(&text64::decode(literal)?)?;
            let mut urls = vec![];
            for img in markup.select("img[src]")? {
                urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
            }
            if urls.is_empty() {
                return Err(UNSUPPORTED.into());
            }
            return Ok(Images::Direct(urls));
        }
    }
    Err(UNSUPPORTED.into())
}
