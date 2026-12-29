use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("連載作品", "/rensai"),
        ("連載終了作品", "/finish"),
        ("ガンガンpixiv", "/pixiv"),
        ("ガンガンGA", "/ga"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

fn data(path: &str) -> ResultOf<Value> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut root = crate::next::props(&doc, |v| v["props"]["pageProps"]["data"].is_object())?;
    Ok(root["props"]["pageProps"]["data"].take())
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("title/").ok_or(DENIED)?).map(|_| ())
}

fn append(books: &mut Vec<BookItem>, rows: &Value) -> ResultOf<()> {
    for row in array(rows)? {
        if row["isNovel"] == true {
            continue;
        }
        let id = row["titleId"].as_u64().ok_or(BAD)?;
        let title = ["title", "header", "name"]
            .into_iter()
            .find_map(|key| row[key].as_str())
            .ok_or(BAD)?;
        books.push(book(
            &format!("title/{id}"),
            title,
            row["imageUrl"].as_str(),
        )?);
        if books.len() > 4096 {
            return Err(LIMIT.into());
        }
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n > 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if !q.is_empty() {
        let page = data(&format!("search/result?keyword={}", encode(q)))?;
        for section in array(&page["sections"])? {
            append(&mut books, &section["titleLinks"])?;
        }
    } else {
        let path = if mode == "popular" {
            "/rensai"
        } else {
            CATEGORY.selected(filters)?.unwrap_or("/rensai")
        };
        let page = data(path.trim_start_matches('/'))?;
        match path {
            "/ga" => {
                append(&mut books, &page["ongoingTitleSection"]["titles"])?;
                append(&mut books, &page["finishedTitleSection"]["titles"])?;
            }
            "/pixiv" => append(&mut books, &page["ganganTitles"])?,
            "/rensai" | "/finish" => {
                for section in array(&page["titleSections"])? {
                    append(&mut books, &section["titles"])?;
                }
            }
            _ => return Err(UNSUPPORTED.into()),
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let page = data(path)?;
    let row = &page["default"];
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["titleName"])?.into(),
        author: row["author"].as_str().map(str::to_owned),
        status: None,
        genres: vec![],
        description: row["description"].as_str().map(str::to_owned),
        cover_url: cover(row["imageUrl"].as_str()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let page = data(path)?;
        for item in array(&page["default"]["chapters"])? {
            if !item["status"].is_null() && item["status"].as_u64().unwrap_or(0) < 4 {
                continue;
            }
            let Some(id) = item["id"].as_u64() else {
                continue;
            };
            let mut title = required(&item["mainText"])?.to_owned();
            if let Some(sub) = item["subText"].as_str().filter(|s| !s.is_empty()) {
                title.push_str(&format!(" - {sub}"));
            }
            chapters.push(chapter(path, &id.to_string(), &title, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let page = data(&format!("{path}/chapter/{}", decimal(id)?))?;
    let mut urls = vec![];
    for item in array(&page["pages"])? {
        let data = if item["image"].is_null() {
            &item["linkImage"]
        } else {
            &item["image"]
        };
        let url = image(SITE, required(&data["imageUrl"])?)?;
        if origin(&url)? != SITE {
            return Err(DENIED.into());
        }
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}
