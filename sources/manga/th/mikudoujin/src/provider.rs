use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "ประเภท",
    options: &[
        ("ทั้งหมด", ""),
        ("โดจิน แปลไทย", "category/โดจิน แปลไทย"),
        ("Ahegao", "genre/Ahegao"),
        ("NTR", "genre/NTR"),
        ("SM", "genre/SM"),
        ("Uncensored", "genre/Uncensored"),
        ("Yaoi", "genre/Yaoi"),
        ("Yuri", "genre/Yuri"),
        ("ครอบครัว", "genre/ครอบครัว"),
        ("คอมดี้", "genre/คอมดี้"),
        ("ซิสเตอร์", "genre/ซิสเตอร์"),
        ("ดราม่า", "genre/ดราม่า"),
        ("ตำรวจ", "genre/ตำรวจ"),
        ("นมปานกลาง", "genre/นมปานกลาง"),
        ("นมเล็ก", "genre/นมเล็ก"),
        ("นมใหญ่", "genre/นมใหญ่"),
        ("นักเรียน", "genre/นักเรียน"),
        ("บังคับ", "genre/บังคับ"),
        ("ปีศาจ นางฟ้า แวมไพร์", "genre/ปีศาจ นางฟ้า แวมไพร์"),
        ("ผี-ซอมบี้", "genre/ผี-ซอมบี้"),
        ("พยาบาล", "genre/พยาบาล"),
        ("พี่สาว น้องสาว", "genre/พี่สาว น้องสาว"),
        ("ฟุตะนาริ", "genre/ฟุตะนาริ"),
        ("ภาพสี", "genre/ภาพสี"),
        ("มิโกะ", "genre/มิโกะ"),
        ("ลักหลับ", "genre/ลักหลับ"),
        ("สลับร่าง ชาย หญิง", "genre/สลับร่าง ชาย หญิง"),
        ("สะกดจิต", "genre/สะกดจิต"),
        ("สาวกีฬา", "genre/สาวกีฬา"),
        ("สาวดุ้น", "genre/สาวดุ้น"),
        ("สาวผิวแทน", "genre/สาวผิวแทน"),
        ("สาวมอนสเตอร์", "genre/สาวมอนสเตอร์"),
        ("สาวหูสัตว์", "genre/สาวหูสัตว์"),
        ("สาวออฟฟิศ", "genre/สาวออฟฟิศ"),
        ("สาวเกล", "genre/สาวเกล"),
        ("สาวแว่น", "genre/สาวแว่น"),
        ("สาวใหญ่/แม่บ้าน", "genre/สาวใหญ่/แม่บ้าน"),
        ("หนวด-สัตว์", "genre/หนวด-สัตว์"),
        ("หยุดเวลา", "genre/หยุดเวลา"),
        ("อาจารย์", "genre/อาจารย์"),
        ("ฮาร์ดคอร์", "genre/ฮาร์ดคอร์"),
        ("ฮาเร็ม", "genre/ฮาเร็ม"),
        ("เมด สาวใช้ สาวคาเฟ่", "genre/เมด สาวใช้ สาวคาเฟ่"),
        ("เอลฟ์", "genre/เอลฟ์"),
        ("แฟนตาซี", "genre/แฟนตาซี"),
        ("โซ", "genre/โซ"),
        ("โดนรุม", "genre/โดนรุม"),
        ("โรแมนติก", "genre/โรแมนติก"),
        ("โล", "genre/โล"),
        ("ไอดอล", "genre/ไอดอล"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")?;
    if matches!(
        path.trim_end_matches('/'),
        "genre" | "category" | "member" | "controller" | "assets" | "uploads" | "search" | "api"
    ) {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let doc = if q.is_empty() {
        let genre = GENRE.selected(filters)?.unwrap_or("");
        let route = if genre.is_empty() {
            String::new()
        } else {
            format!(
                "{}/",
                genre.split('/').map(encode).collect::<Vec<_>>().join("/")
            )
        };
        document(&format!("{SITE}/{route}?page={n}"))?
    } else {
        form_document(
            &format!("{SITE}/controller/search/general/"),
            &format!("keysearch={}", encode(q)),
        )?
    };
    let mut books = vec![];
    for el in doc.select("div.col-6.inz-col")? {
        let Some(a) = el.select_first("a")? else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&a, "div.inz-title")?.ok_or(BAD)?,
            attr(&a, "img", "src")?.as_deref(),
        )?);
    }
    let more = q.is_empty()
        && !books.is_empty()
        && doc
            .select("button.btn-secondary:not([disabled])")?
            .iter()
            .any(|el| el.text().contains("Older"));
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first("div.sr-card-body")?.ok_or(BAD)?;
    let links = doc.select("table.table-episode tr td a")?;
    let completed = links.is_empty()
        || links
            .iter()
            .any(|el| el.text().split_whitespace().last() == Some("จบ"));
    Ok(BookDetails {
        key,
        title: field(&doc, "title")?.ok_or(BAD)?,
        author: info
            .select("div.col-md-8 p a.badge-secondary")?
            .get(2)
            .map(Node::text),
        genres: info
            .select("div.col-md-8 div.tags a")?
            .iter()
            .map(Node::text)
            .collect(),
        description: field(&info, "div.col-md-8")?,
        cover_url: cover(attr(&info, "div.col-md-4 img", "src")?.as_deref()),
        status: completed.then(|| "Completed".into()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let rows = doc.select("table.table-episode tr")?;
    let mut chapters = vec![];
    if rows.is_empty() && doc.select_first("div.sr-card-body")?.is_some() {
        chapters.push(chapter(path, path, "Chapter 1", Some(1.0))?);
    }
    for (i, row) in rows.iter().enumerate() {
        let Some(a) = row.select_first("td a")? else {
            continue;
        };
        let title = a.text();
        let number = title
            .split_whitespace()
            .last()
            .and_then(|s| s.parse().ok())
            .unwrap_or((i + 1) as f32);
        chapters.push(chapter(path, &href(&a)?, &title, Some(number))?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        "div#v-pills-tabContent img.lazy, div#v-pills-tabContent img.page-img",
        &["data-src", "src"],
        false,
    )
}
