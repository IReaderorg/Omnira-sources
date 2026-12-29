use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = match mode {
        "search" => format!("{SITE}/mangas?search={}", encode(q)),
        "latest" if n > 1 => format!("{SITE}/latest/{n}"),
        _ => format!("{SITE}/"),
    };
    let doc = document(&url)?;
    let selectors: &[&str] = if mode == "popular" {
        &[
            "div#top_day div.story_item",
            "div#top_month div.story_item",
            "div#top_all div.story_item",
        ]
    } else {
        &["div.recoment_box div.story_item"]
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut books = vec![];
    for selector in selectors {
        for row in doc.select(selector)? {
            let a = row.select_first(".mg_name a")?.ok_or(BAD)?;
            let path = href(&a)?;
            validate(&path)?;
            if seen.insert(path.clone()) {
                let src = attr(&row, "img", "src")?;
                books.push(book(
                    &path,
                    &a.text(),
                    src.as_deref().and_then(|s| s.split('?').next()),
                )?);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: mode == "latest" && doc.select_first(".pagination a[rel='next']")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = field(&doc, "h1")?.ok_or(BAD)?;
    let mut author = None;
    let mut info = vec![];
    let mut aliases = vec![];
    for row in doc.select(".detail_listInfo > .item")? {
        let label = field(&row, ".info_label")?.unwrap_or_default();
        let Some(value) =
            field(&row, ".info_label + .info_value")?.filter(|s| s != "Updating" && s != "-")
        else {
            continue;
        };
        if label.contains("著者") {
            author = Some(value);
        } else if label.contains("雑誌") || label.contains("ビュー") {
            info.push(format!("{label} {value}"));
        } else if label.contains("ほかの名前") {
            for name in value.split(',').map(str::trim) {
                if !name.is_empty()
                    && name != title
                    && name != "Updating"
                    && !aliases.iter().any(|s| s == name)
                {
                    aliases.push(name.to_owned());
                }
            }
        }
    }
    if let Some(count) = field(&doc, ".detail_groupButton p > span")?.filter(|s| s != "0") {
        info.push(format!("購読者数：{count}"));
    }
    info.extend(field(&doc, ".detail_reviewContent")?.filter(|s| s != "Updating"));
    if !aliases.is_empty() {
        info.push(format!("ほかの名前：\n{}", aliases.join("\n")));
    }
    Ok(BookDetails {
        key,
        title,
        author,
        description: (!info.is_empty()).then(|| info.join("\n\n")),
        genres: doc
            .select(".detail_listInfo a[href*='/genres/']")?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(attr(&doc, ".detail_avatar img", "src")?.as_deref()),
        status: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "div.chapter_box div.item a.chapter_num", |a| {
        let text = a.text();
        Ok(text.strip_prefix('#').unwrap_or(&text).trim_start().into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let raw = doc
        .select("script")?
        .iter()
        .find_map(|el| {
            let script = el.outer_html();
            let rest = script
                .split_once("slides_p_path")?
                .1
                .trim_start()
                .strip_prefix('=')?;
            rest.split_once(';')
                .map(|(list, _)| list.trim().to_string())
        })
        .ok_or(BAD)?;
    let body = raw.strip_suffix(']').ok_or(BAD)?.trim_end();
    let list = format!("{}]", body.strip_suffix(',').unwrap_or(body));
    let slides: Vec<String> = serde_json::from_str(&list).map_err(|_| BAD)?;
    if slides.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut urls = vec![];
    for encoded in slides {
        let url = crate::text64::decode(&encoded)?;
        origin(&url)?;
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}
