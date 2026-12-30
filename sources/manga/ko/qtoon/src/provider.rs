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
    options: &[("인기순", "C"), ("최신순", "N"), ("무료 회차순", "F")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "장르",
    options: &[
        ("전체", ":"),
        ("로맨스", "1:1"),
        ("BL", "2:2"),
        ("TL", "-:4"),
        ("드라마", "5:5"),
        ("판타지, 액션", "7:7"),
    ],
};

const LIST: &str = "toon/list.mg?tcode=";
const VIEW: &str = "toon/view.mg";
const COVER: &str = "https://im.qtoon.co.kr";
const DOMAIN: &str = "qtoon.co.kr";
const TITLE: &str = ".title_infobox .infotx_tit";

#[path = "../../../../../templates/mihon_regional/korean_store.rs"]
mod store;
pub use store::filters;
const WORK: &str = "toon/code/";
#[path = "identity.rs"]
mod identity;
pub use identity::{Store, catalog, chapters, details, images, validate};

fn list(kind: char, genre: &str, sort: &str, offset: u32) -> ResultOf<(Value, bool)> {
    let category = if kind == 'T' { "toon" } else { "comics" };
    let args = format!("guid={genre}&ln={offset}&s={sort}");
    let data = form_query(&format!("{SITE}/{category}/index_content.mg"), &args)?;
    let more = data["remain"].as_bool().ok_or(BAD)?;
    Ok((data, more))
}

fn lookup(q: &str, kinds: &str) -> ResultOf<Vec<BookItem>> {
    let doc = document(&format!("{SITE}/search/?q={}", encode(q)))?;
    let mut books = vec![];
    for item in doc.select("#list_area li")? {
        let Some(raw) = item.attr("id") else { continue };
        let Some(kind) = raw.chars().next() else {
            continue;
        };
        if kinds.contains(kind) {
            books.push(store::card(
                &raw[1..],
                &field(&item, ".infotx_tit")?.ok_or(BAD)?,
            )?);
        }
    }
    Ok(books)
}

fn metadata(doc: &Node, key: String, cover_url: Option<String>) -> ResultOf<BookDetails> {
    let raw = field(doc, TITLE)?.ok_or(BAD)?;
    let tags = field(doc, ".title_infobox .infotx_tit .infotx_rsp")?.unwrap_or_default();
    let title = raw.strip_suffix(&tags).unwrap_or(&raw).trim().to_owned();
    let mut authors = vec![];
    for row in doc.select(".title_infobox .infotx")? {
        if (row.text().contains("그림") || row.text().contains('글'))
            && let Some(name) = field(&row, ".aname")?
        {
            authors.push(name.replace('/', ", "));
        }
    }
    Ok(BookDetails {
        key,
        title,
        cover_url,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: field(doc, "#summary")?,
        status: field(doc, ".title_cmt")?,
        genres: tags
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
    })
}

fn variable<'a>(text: &'a str, name: &str) -> ResultOf<&'a str> {
    let (_, rest) = text.split_once(&format!("var {name} = ")).ok_or(BAD)?;
    let (value, _) = rest.split_once(';').ok_or(BAD)?;
    Ok(value.trim().trim_matches('\''))
}

fn chapter_index(doc: &Node, path: &str, _: &str) -> ResultOf<Vec<ChapterItem>> {
    let script = doc
        .select("script")?
        .iter()
        .map(Node::outer_html)
        .find(|s| s.contains("var ent = "))
        .ok_or(BAD)?;
    let id = store::code(variable(&script, "ent")?)?;
    let unit = variable(&script, "section")?;
    let response = form_query(
        &format!("{SITE}/toon/list_content.mg"),
        &format!("tuid={id}"),
    )?;
    let mut result = vec![];
    for row in array(&response["s"])? {
        let fields: Vec<_> = required(row)?.split('|').collect();
        if fields.len() < 12 {
            return Err(BAD.into());
        }
        if fields[3] != "F" {
            continue;
        }
        let mut name = format!("{}{unit}", fields[6]);
        if !fields[11].is_empty() {
            name.push_str(&format!(" - {}", fields[11]));
        }
        let number = if unit == "권" {
            None
        } else {
            fields[6].parse().ok()
        };
        result.push(chapter(path, fields[10], &name, number)?);
    }
    Ok(result)
}

fn viewer(doc: &Node) -> ResultOf<Vec<String>> {
    let script = doc
        .select("script")?
        .iter()
        .map(Node::outer_html)
        .find(|s| s.contains("var img_list = ["))
        .ok_or(DENIED)?;
    let host = variable(&script, "img_host")?.trim_end_matches('/');
    origin(&format!("{host}/"))?;
    let list = script
        .split_once("var img_list = [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .ok_or(BAD)?
        .0;
    let mut urls = vec![];
    for name in list
        .split('\'')
        .skip(1)
        .step_by(2)
        .filter(|s| !s.is_empty())
    {
        let url = format!("{host}/{name}.jpg");
        origin(&url)?;
        urls.push(url);
    }
    Ok(urls)
}
