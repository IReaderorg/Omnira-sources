use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Mặc định", ""),
        ("Mới cập nhật", "modified"),
        ("Truyện mới", "date"),
        ("Bình luận", "comment_count"),
        ("Tên truyện", "title"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Thứ tự",
    options: &[("Giảm dần", "desc"), ("Tăng dần", "asc")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), DIRECTION.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut path = "manga".to_owned();
    let mut args = vec![];
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.teamsany.com/"))
    {
        let link = local_path(raw)?;
        if link.starts_with("genre/") {
            work_path(&link, "genre/")?;
            path = link.trim_end_matches('/').into();
        } else {
            let series = if link.starts_with("manga/") {
                format!("{}/", link.trim_end_matches('/'))
            } else {
                work_path(&link, "")?;
                let doc = document(&format!("{SITE}/{}/", link.trim_end_matches('/')))?;
                href(&doc.select_first(".sbdbti a[href*='/manga/']")?.ok_or(BAD)?)?
            };
            validate(&series)?;
            return Ok(one_book(details(&series)?));
        }
    } else if mode == "popular" {
        args.push("orderby=comment_count".to_string());
    } else if mode == "latest" {
        args.push("orderby=modified".to_string());
    } else {
        if !q.is_empty() {
            args.push(format!("s={}", encode(q)));
        }
        if let Some(sort) = SORT.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("orderby={sort}"));
            args.push(format!(
                "order={}",
                DIRECTION.selected(filters)?.unwrap_or("desc")
            ));
        }
    }
    let mut url = format!("{SITE}/{path}/");
    if n > 1 {
        url.push_str(&format!("page/{n}/"));
    }
    if !args.is_empty() {
        url.push('?');
        url.push_str(&args.join("&"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for link in doc.select("div.animposx > a")? {
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&link, ".title")?.ok_or(BAD)?,
            attr(&link, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first(".pagination a:has(.fa-caret-right)")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    let mut lines = vec![];
    let mut status = None;
    let mut author = None;
    lines.extend(field(&doc, ".infox .desc .entry-content")?);
    for span in doc.select(".spe span")? {
        let Some(label) = field(&span, "b")? else {
            continue;
        };
        let text = span.text();
        let value = text
            .trim_start_matches(&label)
            .trim_start_matches([' ', ':']);
        match label.as_str() {
            "Tác Giả" => author = Some(value.into()),
            "Tình Trạng" => status = Some(value.into()),
            "Tên Khác" | "Nhóm Dịch" => lines.push(value.into()),
            "Type" => genres.push(value.into()),
            _ => {}
        }
    }
    for a in doc.select(".infox .genre-info a")? {
        let name = a.text();
        if !genres.contains(&name) {
            genres.push(name);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".infox h1.entry-title")?.ok_or(BAD)?,
        status,
        author,
        genres,
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        cover_url: cover(attr(&doc, ".infoanime .thumb img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut dates = vec![];
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        publication.title = field(&doc, ".infox h1.entry-title")?;
        let mut group = None;
        for span in doc.select(".spe span")? {
            if field(&span, "b")?.as_deref() == Some("Nhóm Dịch") {
                group = Some(
                    span.text()
                        .trim_start_matches("Nhóm Dịch")
                        .trim_start_matches([' ', ':'])
                        .to_owned(),
                );
                break;
            }
        }
        for row in doc.select("#chapter_list li")? {
            let link = row.select_first(".lchx a")?.ok_or(BAD)?;
            let number = field(&row, ".eps chapter")?.and_then(|s| {
                s.split(|c: char| c != '.' && !c.is_ascii_digit())
                    .next()?
                    .parse()
                    .ok()
            });
            let item = chapter(path, &href(&link)?, &link.text(), number)?;
            publication.credit(&item, group.as_deref());
            dates.push(
                field(&row, ".date")?
                    .and_then(|date| day_first(&date.replace('/', ".")))
                    .map(|date| format!("{date}T00:00:00+07:00"))
                    .unwrap_or_default(),
            );
            chapters.push(item);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        publication,
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "div.reader-area img", &["src"], false)
}
