// SPDX-License-Identifier: Apache-2.0
use crate::{NAME, SITE, reader::*};

const WORK: &str = "series/one";
const VIEWER: &str = "fc2-imageviewer/";

#[derive(Default)]
pub struct Single;
impl Profile for Single {
    const RELATIVE_PREFIX: Option<&'static str> = Some("series/");
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path != WORK {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    Ok(BookDetails {
        key: WORK.into(),
        title: NAME.into(),
        author: Some("ONE".into()),
        status: Some("Ongoing".into()),
        cover_url: Some(format!("{SITE}/top.jpg")),
        description: None,
        genres: vec![],
    })
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let direct = q == SITE
        || q == format!("{SITE}/")
        || (q.starts_with(&format!("{SITE}/{VIEWER}?")) && viewer_id(q).is_ok());
    if n == 1 && (NAME.contains(q) || direct) {
        return Ok(one_book(details(WORK)?));
    }
    Ok(BookPage {
        books: vec![],
        has_next_page: false,
    })
}

fn viewer_id(href: &str) -> ResultOf<String> {
    let (url, args) = href.split_once('?').ok_or(DENIED)?;
    let path = url
        .strip_prefix("http://galaxyheavyblow.web.fc2.com/")
        .unwrap_or(url);
    if local_path(path.trim_start_matches("./"))? != VIEWER {
        return Err(DENIED.into());
    }
    let param = |name: &str| -> ResultOf<&str> {
        let mut values = args.split('&').filter_map(|p| p.strip_prefix(name));
        let value = values.next().ok_or(DENIED)?;
        if values.next().is_some()
            || value.is_empty()
            || value.len() > 64
            || !value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            return Err(DENIED.into());
        }
        Ok(value)
    };
    Ok(format!("{}/{}", param("aid=")?, param("iid=")?))
}

fn chapter_number(title: &str) -> Option<f32> {
    title
        .trim()
        .strip_prefix('第')?
        .strip_suffix('話')?
        .chars()
        .map(|ch| match ch {
            '０'..='９' => char::from(b'0' + (ch as u32 - '０' as u32) as u8),
            '．' => '.',
            _ => ch,
        })
        .collect::<String>()
        .parse()
        .ok()
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/"))?;
        for link in doc.select("a[href*='fc2-imageviewer']")?.iter().rev() {
            let id = viewer_id(&link.attr("href").ok_or(BAD)?)?;
            let title = link.text();
            chapters.push(chapter(path, &id, &title, chapter_number(&title))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let folder = format!("{SITE}/{VIEWER}{id}");
    let data = xhr_json(&format!("{folder}/metadata.json"))?;
    let mut urls = vec![];
    for item in array(&data["imageItemList"])? {
        let file = required(&item["fileName"])?;
        if file.starts_with('.')
            || !file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(DENIED.into());
        }
        urls.push(format!("{folder}/{file}"));
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_width_numbers() {
        assert_eq!(chapter_number("第１２．５話"), Some(12.5));
        assert_eq!(chapter_number("番外編"), None);
    }
    #[test]
    fn only_one_of_each_viewer_id() {
        assert!(viewer_id("/fc2-imageviewer/?aid=1&iid=2&aid=3").is_err());
        assert!(viewer_id("/fc2-imageviewer/?iid=..&aid=1").is_err());
        assert_eq!(
            viewer_id("fc2-imageviewer/?iid=2&aid=1").as_deref(),
            Ok("1/2")
        );
    }
}
