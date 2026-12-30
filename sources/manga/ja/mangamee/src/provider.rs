// SPDX-License-Identifier: Apache-2.0
//! MangaMee public title, free episode and plain page DTOs. See NOTICE.
use crate::{SITE, reader::*, wire::Message};
use mihon_flight::Models;
use omnira_source_sdk::{
    host::request::{Request, Response},
    simple::encode_query_component as encode,
};

const WEB: &str = "https://prod2-android.manga-mee.jp/web/v1/title_detail";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn positive(id: &str) -> ResultOf<&str> {
    if decimal(id)?.starts_with('0') || id.parse::<i32>().is_err() {
        return Err(DENIED.into());
    }
    Ok(id)
}

fn series(path: &str) -> ResultOf<&str> {
    positive(path.strip_prefix("detail/").ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    series(path).map(|_| ())
}

fn get(url: String, bytes: bool) -> ResultOf<Response> {
    let mut req = Request::get(url);
    req.bytes = bytes;
    let reply = req.send()?;
    if reply.final_url != req.url.split('?').next().ok_or(BAD)? {
        return Err(DENIED.into());
    }
    match reply.status {
        200 => Ok(reply),
        401 | 403 => Err(DENIED.into()),
        404 | 410 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn model(route: &str, field: &str) -> ResultOf<Value> {
    // Ordinary GET only. No RSC header or alternate client identity.
    // Accept public Next.js data in the document or a plain component response.
    let reply = get(format!("{SITE}/{route}"), false)?;
    let body = reply.body.trim_start();
    let models = if body.starts_with('<') {
        Models::document(&Node::parse(body)?)?
    } else {
        Models::rows(body)?
    };
    models.select(|item| item.get(field).is_some())
}

fn collection(mode: &str, query: &str) -> ResultOf<Value> {
    if mode == "search" && !query.is_empty() {
        if matches!(query, "." | "..")
            || query.contains(['/', '\\'])
            || query.chars().any(char::is_control)
        {
            return Err(DENIED.into());
        }
        return Ok(model(
            &format!("search-result/keyword/{}", encode(query)),
            "popularTitles",
        )?["popularTitles"]
            .take());
    }
    if mode == "latest" {
        return Ok(model("title-list/todaysupdate", "titleGroup")?["titleGroup"].take());
    }
    let mut view = model("title-list/ranking", "all")?;
    let rank = view
        .get_mut("all")
        .and_then(|a| a.get_mut("rankingList"))
        .ok_or(BAD)?;
    let position = array(rank)?
        .iter()
        .position(|item| item["name"] == "総合")
        .ok_or(BAD)?;
    Ok(rank[position].take())
}

fn identifier(row: &Value) -> ResultOf<String> {
    let id = row["id"].as_u64().ok_or(BAD)?.to_string();
    positive(&id)?;
    Ok(id)
}

pub fn catalog(mode: &str, query: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = BookPage {
        books: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page);
    }
    let list = collection(mode, query)?;
    for row in array(&list["titles"])? {
        let id = identifier(row)?;
        let path = format!("detail/{id}");
        page.books.push(book(
            &path,
            required(&row["name"])?,
            row["largeImage"]["src"].as_str(),
        )?);
    }
    Ok(page)
}

fn fetch(path: &str, chapter: Option<&str>) -> ResultOf<Vec<u8>> {
    let id = series(path)?;
    let mut url = format!("{WEB}?title_id={id}");
    if let Some(chapter) = chapter {
        url.push_str("&episode_id=");
        url.push_str(positive(chapter)?);
    }
    Ok(get(url, true)?.bytes)
}

fn name<'a>(title: &Message<'a>) -> ResultOf<&'a str> {
    title
        .text(2)?
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| BAD.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let bytes = fetch(path, None)?;
    let detail = Message::parse(&bytes)?;
    let title = detail.message(1)?;
    let mut genres = vec![];
    for tag in detail.rows(3) {
        genres.push(name(&tag?)?.to_owned());
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: name(&title)?.into(),
        author: title.text(6)?.map(str::to_owned),
        description: title.text(4)?.map(str::to_owned),
        cover_url: cover(title.text(9)?),
        genres,
        status: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let list = model(&format!("all-episodes/{}", series(path)?), "allEpisodes")?;
    for episode in array(&list["allEpisodes"]["episodes"])?.iter().rev() {
        // A missing flag gives no evidence of public access.
        if episode["isFree"].as_bool() != Some(true) {
            continue;
        }
        page.chapters.push(chapter(
            path,
            &identifier(episode)?,
            required(&episode["title"])?,
            None,
        )?);
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    // The episode list carries no series title. Bind the separate title
    // lookup to this one selection for comparison with the viewer response.
    let bytes = fetch(path, None)?;
    let title = name(&Message::parse(&bytes)?.message(1)?)?;
    let mut publication = Publication::titled(title);
    publication.current_index = Some(Value::String(title.into()));
    Ok(Index { page, publication })
}

fn pages(bytes: &[u8], title: &str) -> ResultOf<Vec<String>> {
    let viewer = Message::parse(bytes)?;
    if name(&viewer.message(1)?)? != title {
        return Err(DENIED.into());
    }
    let mut urls = Vec::new();
    for row in viewer.rows(13) {
        let Some(image) = row?.maybe_message(1)? else {
            continue;
        };
        // Field 7 is mandatory. Only the empty, unchanged delivery branch
        // is supported. Never interpret, log or forward a nonempty value.
        if !image.text(7)?.ok_or(BAD)?.is_empty() {
            return Err(UNSUPPORTED.into());
        }
        if urls.len() >= 1024 {
            return Err(LIMIT.into());
        }
        let url = image.text(2)?.ok_or(BAD)?;
        origin(url)?;
        urls.push(url.to_owned());
    }
    // The website supplies no page list for app-only episodes.
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(urls)
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let title = required(selection.index()?)?;
    pages(&fetch(selection, Some(id))?, title).map(Images::Direct)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_must_round_trip_without_new_arguments() {
        assert_eq!(series("detail/21"), Ok("21"));
        for bad in [
            "detail/0",
            "detail/01",
            "detail/-1",
            "detail/1?episode_id=2",
            "detail/2147483648",
            "detail/1/2",
        ] {
            assert!(series(bad).is_err());
        }
    }

    #[test]
    fn empty_viewer_and_protected_image_cannot_be_read() {
        let title = [10, 3, 18, 1, b'x'];
        assert_eq!(pages(&title, "other"), Err(DENIED.to_owned()));
        assert_eq!(pages(&title, "x"), Err(DENIED.to_owned()));
        let protected = [&title[..], &[106, 5, 10, 3, 58, 1, b'q']].concat();
        assert_eq!(pages(&protected, "x"), Err(UNSUPPORTED.to_owned()));
    }
}
