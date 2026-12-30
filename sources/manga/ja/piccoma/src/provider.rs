// SPDX-License-Identifier: GPL-3.0-or-later
//! Piccoma, based on Keiyoushi src/ja/piccoma (Apache 2.0). See NOTICE.
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

const RANKING: &[(&str, &str)] = &[
    ("(マンガ) 総合", "K/P/0"),
    ("(マンガ) ファンタジー", "K/P/2"),
    ("(マンガ) 恋愛", "K/P/1"),
    ("(マンガ) アクション", "K/P/5"),
    ("(マンガ) ドラマ", "K/P/3"),
    ("(マンガ) ホラー・ミステリー", "K/P/7"),
    ("(マンガ) 裏社会・アングラ", "K/P/9"),
    ("(マンガ) スポーツ", "K/P/6"),
    ("(マンガ) グルメ", "K/P/10"),
    ("(マンガ) 日常", "K/P/4"),
    ("(マンガ) 雑誌", "K/P/16"),
    ("(マンガ) TL", "K/P/13"),
    ("(マンガ) BL", "K/P/14"),
    ("(Smartoon) All", "S/P/0"),
    ("(Smartoon) ファンタジー", "S/P/2"),
    ("(Smartoon) 恋愛", "S/P/1"),
    ("(Smartoon) アクション", "S/P/5"),
    ("(Smartoon) ドラマ", "S/P/3"),
    ("(Smartoon) ホラー・ミステリー", "S/P/7"),
    ("(Smartoon) 裏社会・アングラ", "S/P/9"),
    ("(Smartoon) スポーツ", "S/P/6"),
    ("(Smartoon) グルメ", "S/P/10"),
    ("(Smartoon) 日常", "S/P/4"),
    ("(Smartoon) TL", "S/P/13"),
    ("(Smartoon) BL", "S/P/14"),
];

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Select {
        id: "ranking".into(),
        label: "ランキング".into(),
        options: RANKING.iter().map(|(s, _)| (*s).into()).collect(),
    }]
}

fn product(path: &str) -> ResultOf<&str> {
    decimal(path.strip_prefix("web/product/").ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    product(path).map(|_| ())
}

fn search(q: &str, n: u32) -> ResultOf<BookPage> {
    let response = xhr_json(&format!(
        "{SITE}/web/search/result_ajax/list?word={}&page={n}&tab_type=T",
        encode(q)
    ))?;
    let data = &response["data"];
    let mut books = vec![];
    for row in array(&data["products"])? {
        if row["is_audio"] == 1 || row["is_anime"] == 1 {
            continue;
        }
        let id = row["id"].as_u64().filter(|id| *id > 0).ok_or(BAD)?;
        let path = format!("web/product/{id}");
        validate(&path)?;
        books.push(book(&path, required(&row["title"])?, row["img"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) < data["total_page"].as_u64().ok_or(BAD)?,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, values: &[FilterValue]) -> ResultOf<BookPage> {
    if !q.is_empty() {
        return search(q, n);
    }
    let latest = mode == "latest";
    let (url, selector, name, image_selector, attribute) = if latest {
        (
            format!("{SITE}/web/weekday/product/list?page={n}"),
            "li a",
            ".PCOM-prdList_title span",
            "img",
            "src",
        )
    } else {
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let label = filter_text(values, "ranking");
        let suffix = RANKING
            .iter()
            .find(|(s, _)| *s == label)
            .map_or("K/P/0", |(_, path)| *path);
        (
            format!("{SITE}/web/ranking/{suffix}"),
            "section.PCM-productRanking li > a",
            ".PCM-rankingProduct_title p",
            "img.js_lazy",
            "data-original",
        )
    };
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for row in doc.select(selector)? {
        if latest && row.select_first("div.PCOM-prdList_info")?.is_none() {
            continue;
        }
        let path = href(&row)?.trim_end_matches('/').to_owned();
        validate(&path)?;
        if seen.insert(path.clone()) {
            let src = attr(&row, image_selector, attribute)?;
            books.push(book(
                &path,
                &field(&row, name)?.ok_or(BAD)?,
                src.as_deref(),
            )?);
        }
    }
    if books.is_empty() {
        return Err(BAD.into());
    }
    Ok(BookPage {
        books,
        has_next_page: latest && doc.select_first("#js_nextPage")?.is_some(),
    })
}

fn labels(doc: &Node, selector: &str) -> ResultOf<Vec<String>> {
    Ok(doc
        .select(selector)?
        .into_iter()
        .map(|n| n.text().trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let author = labels(&doc, "ul.PCM-productAuthor li a")?;
    let status = field(&doc, "ul.PCM-productStatus")?.and_then(|text| {
        if text.contains("連載中") {
            Some("Ongoing".into())
        } else if text.contains("完結") {
            Some("Completed".into())
        } else {
            None
        }
    });
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "h1.PCM-productTitle")?.ok_or(BAD)?,
        author: (!author.is_empty()).then(|| author.join(", ")),
        cover_url: cover(attr(&doc, "img.PCM-productThum_img", "src")?.as_deref()),
        description: field(&doc, "div.PCM-productDesc > p")?,
        genres: labels(
            &doc,
            "ul.PCM-productGenre li a, .PCM-productDesc_tagList li a",
        )?,
        status,
    })
}

fn access(row: &Node, volume: bool) -> ResultOf<Option<(&'static str, Node)>> {
    if volume {
        if let Some(free) = row.select_first(".PCM-prdVol_freeBtn")? {
            return Ok(Some(("v", free)));
        }
        return Ok(row
            .select_first(".PCM-prdVol_trialBtn")?
            .map(|el| ("p", el)));
    }
    if row
        .select_first(
            ".PCM-epList_status_point, .PCM-epList_status_waitfree, .PCM-epList_status_zeroPlus",
        )?
        .is_some()
    {
        return Ok(None);
    }
    Ok(row
        .select_first("a[data-episode_id][data-product_id]")?
        .map(|el| ("e", el)))
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let mut book_title = None;
    for (edition, selector, label) in [
        ("V", "ul#js_volumeList li", "div.PCM-prdVol_title h2"),
        ("E", "ul#js_episodeList li", "div.PCM-epList_title h2"),
    ] {
        let doc = document(&format!("{SITE}/{path}/episodes?etype={edition}"))?;
        if let Some(title) = field(&doc, ".PCM-headTitle_name")? {
            if book_title.as_ref().is_some_and(|t| t != &title) {
                return Err(BAD.into());
            }
            book_title = Some(title);
        } else if doc.select_first(selector)?.is_none() {
            return Err(BAD.into());
        }
        for row in doc.select(selector)? {
            let Some((kind, link)) = access(&row, edition == "V")? else {
                continue;
            };
            if link.attr("data-product_id").as_deref() != Some(product(path)?) {
                return Err(DENIED.into());
            }
            let episode = link.attr("data-episode_id").ok_or(BAD)?;
            let raw = field(&row, label)?.ok_or(BAD)?;
            let title = book_title
                .as_ref()
                .and_then(|s| raw.strip_prefix(s.as_str()))
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .unwrap_or(&raw);
            // A trial is a separate identity even if the publisher later reuses its ID.
            let label = if kind == "p" {
                format!("試し読み · {title}")
            } else {
                title.to_owned()
            };
            page.chapters.push(chapter(
                path,
                &format!("{kind}-{}", decimal(&episode)?),
                &label,
                None,
            )?);
        }
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Index {
        page,
        publication: book_title
            .as_deref()
            .map(Publication::titled)
            .unwrap_or_default(),
    })
}

fn plain_pages(input: &str) -> ResultOf<Images> {
    let assignment = input.split_once("var _rcm_").map_or(input, |(v, _)| v);
    let data = omnira_cloud_video::embedded::assignment(assignment, "_pdata_").map_err(|_| BAD)?;
    if data["isScrambled"].as_bool() != Some(false) {
        return Err(DENIED.into());
    }
    let entries = if data["img"].is_null() {
        &data["contents"]
    } else {
        &data["img"]
    };
    let mut urls = vec![];
    for row in array(entries)? {
        let path = row["path"].as_str().ok_or(BAD)?;
        if path.is_empty() {
            continue;
        }
        if !path.starts_with("//") {
            return Err(DENIED.into());
        }
        if urls.len() >= 1024 {
            return Err(LIMIT.into());
        }
        urls.push(image(SITE, path)?);
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let (kind, id) = id.split_once('-').ok_or(DENIED)?;
    if !matches!(kind, "v" | "e" | "p") {
        return Err(DENIED.into());
    }
    let url = format!("{SITE}/web/viewer/{}/{}", product(selection)?, decimal(id)?);
    let doc = document(&url)?;
    let mut selected = None;
    for script in doc.select("script:not([src])")? {
        let text = script.text();
        if text.trim_start().starts_with("var _pdata_") && selected.replace(text).is_some() {
            return Err(BAD.into());
        }
    }
    plain_pages(&selected.ok_or(DENIED)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_explicit_plain_reader_data() {
        for s in [
            "var _pdata_ = {img:[]}",
            "var _pdata_ = {isScrambled:true,img:[{path:'//piccoma.com/a.jpg'}]}",
            "var _pdata_ = {isScrambled:false,isScrambled:true,img:[]}",
            "var _pdata_ = makePages()",
            "var _pdata_ = {isScrambled:false,contents:[{path:'//other.example/#x'}]}",
        ] {
            assert!(plain_pages(s).is_err());
        }
    }

    #[test]
    fn preserves_publisher_order_and_repeated_pages() -> ResultOf<()> {
        let input = "var _pdata_ = {title:'Book',isScrambled:false,contents:[{path:'//piccoma.com/a.jpg'},{path:'//piccoma.com/a.jpg'},]}; var _rcm_ = []";
        let Images::Direct(urls) = plain_pages(input)? else {
            return Err(BAD.into());
        };
        assert_eq!(urls, ["https://piccoma.com/a.jpg"; 2]);
        Ok(())
    }
}
