use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "종류",
    options: &[("전체", "TD"), ("웹툰", "T"), ("만화", "D")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[
        ("인기순", "C"),
        ("최신순", "N"),
        ("랭킹순", "K"),
        ("댓글순", "T"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르",
    options: &[
        ("전체", "0:0"),
        ("무협", "1:1"),
        ("액션", "2:2"),
        ("판타지", "8:8"),
        ("드라마", "4:4"),
        ("로맨스", "47:47"),
        ("BL/GL", "38:23"),
        ("TL", "-:55"),
        ("스릴러", "44:49"),
        ("갬블", "9:9"),
        ("스포츠", "3:3"),
        ("기업", "-:28"),
        ("코믹", "6:6"),
    ],
};

const LIST: &str = "comic/moo_list.mg?tcode=";
const VIEW: &str = "comic/moo_view.mg";
const COVER: &str = "https://im.mootoon.co.kr";
const DOMAIN: &str = "mootoon.co.kr";
const TITLE: &str = ".top_detail .tit";

#[path = "../../../../../templates/mihon_regional/korean_store.rs"]
mod store;
pub use store::filters;
const WORK: &str = "comic/code/";
#[path = "../../qtoon/src/identity.rs"]
mod identity;
pub use identity::{Store, catalog, chapters, details, images, validate};

fn list(kind: char, genre: &str, sort: &str, offset: u32) -> ResultOf<(Value, bool)> {
    let route = if kind == 'T' {
        "mtoon/genre_content2.mg"
    } else {
        "mmanhwa/genre_content.mg"
    };
    let data = form_query(
        &format!("{SITE}/{route}"),
        &format!("guid={genre}&s={sort}&ln={offset}"),
    )?;
    let more = array(&data["title"])?.len() == 30;
    Ok((data, more))
}

fn lookup(q: &str, kinds: &str) -> ResultOf<Vec<BookItem>> {
    let doc = document(&format!("{SITE}/comic/hdsch.mg?hdsch={}", encode(q)))?;
    let mut books = vec![];
    for script in doc.select("script")? {
        let html = script.outer_html();
        let Some((_, rest)) = html.split_once("var data = ") else {
            continue;
        };
        let mut stream = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
        let rows = stream.next().ok_or(BAD)?.map_err(|_| BAD)?;
        for row in array(&rows)? {
            if let Some(kind) = row["type"].as_str()
                && matches!(kind, "T" | "D")
                && kinds.contains(kind)
            {
                books.push(store::card(
                    required(&row["tcode"])?,
                    required(&row["tname"])?,
                )?);
            }
        }
        return Ok(books);
    }
    Err(BAD.into())
}

fn metadata(doc: &Node, key: String, cover_url: Option<String>) -> ResultOf<BookDetails> {
    let mut description = None;
    for script in doc.select("script")? {
        let html = script.outer_html();
        if html.contains("function more_des")
            && let Some((_, rhs)) = html.split_once("innerHTML")
            && let Some(rhs) = rhs.trim_start().strip_prefix('=')
            && let Some(raw) = rhs
                .trim_start()
                .strip_prefix('\'')
                .and_then(|s| s.split_once('\''))
        {
            description = Some(Node::parse(raw.0)?.text());
            break;
        }
    }
    let authors: Vec<_> = doc
        .select(".top_detail .author a")?
        .iter()
        .map(|a| a.text().replace('/', ", "))
        .collect();
    let status = field(doc, "h2.ctitlebar, .episode .tit")?
        .and_then(|s| s.rsplit('-').next().map(|v| v.trim().to_owned()));
    let tags = attr(doc, "meta[name='keywords']", "content")?.unwrap_or_default();
    let genres = tags
        .rsplit(',')
        .next()
        .unwrap_or_default()
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key,
        title: field(doc, TITLE)?.ok_or(BAD)?,
        cover_url,
        description,
        status,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
    })
}

fn chapter_index(doc: &Node, path: &str, id: &str) -> ResultOf<Vec<ChapterItem>> {
    let series = field(doc, TITLE)?.ok_or(BAD)?;
    let index = form_document(
        &format!("{SITE}/comic/moo_list_chapter_content.mg"),
        &format!("tcode={id}&isview=R"),
    )?;
    let mut result = vec![];
    for row in index.select("#list_chap2_d li[onclick]")? {
        if field(&row, ".btn_tli")?.as_deref() != Some("무료") {
            continue;
        }
        let action = row.attr("onclick").ok_or(BAD)?;
        let value = action
            .split_once("f_view('")
            .and_then(|(_, s)| s.split_once('\''))
            .ok_or(BAD)?
            .0
            .replace("%3D", "=");
        let text = field(&row, ".mview_title")?.ok_or(BAD)?;
        let (index, name) = text.split_once('-').ok_or(BAD)?;
        let label = if name == series {
            index.to_owned()
        } else {
            format!("{index} - {name}")
        };
        let number = if index.ends_with('권') {
            None
        } else {
            index
                .trim_end_matches(|c: char| !c.is_ascii_digit())
                .parse()
                .ok()
        };
        result.push(chapter(path, &value, &label, number)?);
    }
    Ok(result)
}

fn viewer(doc: &Node) -> ResultOf<Vec<String>> {
    let mut urls = vec![];
    for img in doc.select("img[data-original]")? {
        // Resolve document-relative images against /comic/moo_view.mg.
        let src = img.attr("data-original").ok_or(BAD)?;
        urls.push(image(&format!("{SITE}/comic"), src.trim())?);
    }
    Ok(urls)
}
