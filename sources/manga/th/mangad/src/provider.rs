use crate::{SITE, reader::*};

const LIST: &str = "%E0%B8%A3%E0%B8%B2%E0%B8%A2%E0%B8%8A%E0%B8%B7%E0%B9%88%E0%B8%AD%E0%B8%A1%E0%B8%B1%E0%B8%87%E0%B8%87%E0%B8%B0";
const CATEGORY: &str = "category/%E0%B8%A3%E0%B8%B2%E0%B8%A2%E0%B8%8A%E0%B8%B7%E0%B9%88%E0%B8%AD%E0%B8%A1%E0%B8%B1%E0%B8%87%E0%B8%87%E0%B8%B0/";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, CATEGORY)
}

fn normalized(name: &str) -> String {
    name.split_whitespace().collect::<String>().to_lowercase()
}

fn series(link: &str) -> ResultOf<String> {
    let path = local_path(link)?.replace("รายชื่อมังงะ", LIST);
    let slug = path
        .strip_prefix(CATEGORY)
        .or_else(|| path.strip_prefix(LIST).and_then(|s| s.strip_prefix('/')))
        .and_then(|s| s.split('/').next())
        .ok_or(BAD)?;
    let result = format!("{CATEGORY}{slug}/");
    validate(&result)?;
    Ok(result)
}

fn list() -> ResultOf<Vec<BookItem>> {
    let doc = document(&format!("{SITE}/{LIST}/"))?;
    let mut books = vec![];
    for row in doc.select("figure.manga-cover-item")? {
        let a = row.select_first("figcaption a")?.ok_or(BAD)?;
        let path = series(&a.attr("href").ok_or(BAD)?)?;
        books.push(book(
            &path,
            &a.text(),
            attr(&row, "img", "src")?.as_deref(),
        )?);
    }
    Ok(books)
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 {
        if mode == "latest" {
            let posts = xhr_json(&format!(
                "{SITE}/wp-json/wp/v2/posts?per_page=100&_fields=link"
            ))?;
            let mut titles: std::collections::BTreeMap<_, _> =
                list()?.into_iter().map(|b| (b.key.clone(), b)).collect();
            for post in array(&posts)? {
                let id = series(required(&post["link"])?)?;
                if let Some(b) = titles.remove(&format!("{SITE}/{id}")) {
                    books.push(b);
                }
            }
        } else if let Some(link) = q
            .strip_prefix(SITE)
            .or_else(|| q.strip_prefix("https://www.manga-d.com"))
        {
            return Ok(one_book(details(&series(link)?)?));
        } else {
            let text = normalized(q);
            books = list()?
                .into_iter()
                .filter(|b| normalized(&b.title).contains(&text))
                .collect();
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn category(path: &str) -> ResultOf<Value> {
    let slug = path
        .strip_prefix(CATEGORY)
        .ok_or(DENIED)?
        .trim_end_matches('/');
    let data = xhr_json(&format!(
        "{SITE}/wp-json/wp/v2/categories?slug={slug}&_fields=id%2Cname%2Cdescription"
    ))?;
    let [item] = array(&data)? else {
        return Err(BAD.into());
    };
    Ok(item.clone())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = category(path)?;
    let key = format!("{SITE}/{path}");
    let cover_url = list()?
        .into_iter()
        .find(|row| row.key == key)
        .and_then(|b| b.cover_url);
    Ok(BookDetails {
        key,
        title: required(&data["name"])?.into(),
        cover_url,
        description: data["description"].as_str().map(str::to_owned),
        status: None,
        author: None,
        genres: vec![],
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let id = category(path)?["id"].as_u64().ok_or(BAD)?;
    let (posts, total) = wordpress_posts(&format!(
        "{SITE}/wp-json/wp/v2/posts?categories={id}&per_page=100&page={n}&_fields=date_gmt%2Ctitle%2Clink"
    ))?;
    let mut chapters = vec![];
    for post in array(&posts)? {
        let link = required(&post["link"])?;
        if series(link)? != path {
            return Err(DENIED.into());
        }
        let id = local_path(link)?.replace("รายชื่อมังงะ", LIST);
        let title = Node::parse(required(&post["title"]["rendered"])?)?.text();
        chapters.push(chapter(path, &id, &title, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: n < total,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select(".entry-content img[src]:not(.manga-d-related-grid img)")? {
        let src = img
            .attr("src")
            .ok_or(BAD)?
            .replacen("http://", "https://", 1);
        urls.push(image(SITE, &src)?);
    }
    Ok(Images::Direct(urls))
}
