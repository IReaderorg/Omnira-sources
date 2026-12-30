// SPDX-License-Identifier: Apache-2.0
//! Public desktop markup from Keiyoushi src/ja/cmoa. No client impersonation,
//! cookies, purchase routes, automatically followed redirects or alternate viewer.
use crate::{SITE, plain, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

const TEXT: &[(&str, &str)] = &[
    ("title_nm", "タイトル名"),
    ("author_nm", "作家名"),
    ("magazine_nm", "雑誌・レーベル"),
    ("publisher_nm", "出版社"),
    ("titletag_nm", "作品タグ"),
];
const CHECK: &[(&str, &str)] = &[
    ("free_cam_flg", "無料版あり"),
    ("sample_up_flg", "立読み増量"),
    ("campaign_flg", "値引き/還元"),
    ("newest_flg", "新着/新刊"),
    ("complete_flg", "完結作品"),
];

struct ChoiceList {
    id: &'static str,
    label: &'static str,
    pairs: &'static [(&'static str, &'static str)],
}

const LISTS: &[ChoiceList] = &[
    ChoiceList {
        id: "genre_id",
        label: "ジャンル",
        pairs: &[
            ("すべてのジャンル", ""),
            ("少女マンガ", "20"),
            ("女性マンガ", "2"),
            ("少年マンガ", "12"),
            ("青年マンガ", "13"),
            ("BLマンガ", "24"),
            ("TLマンガ", "34"),
            ("ハーレクインコミックス", "21"),
            ("アダルトマンガ", "11"),
            ("マンガ雑誌", "28"),
        ],
    },
    ChoiceList {
        id: "point",
        label: "価格",
        pairs: &[
            ("すべての価格", ""),
            ("～100pt", "0-100"),
            ("101pt～500pt", "101-500"),
            ("501pt～1,000pt", "501-1000"),
            ("1,001pt～", "1001-"),
        ],
    },
    ChoiceList {
        id: "review",
        label: "評価",
        pairs: &[
            ("すべての評価", ""),
            ("4.0以上", "review_4"),
            ("3.0以上", "review_3"),
            ("2.0以上", "review_2"),
            ("1.0以上", "review_1"),
            ("レビュー無し", "review_nothing"),
        ],
    },
    ChoiceList {
        id: "sort",
        label: "並び順",
        pairs: &[
            ("オススメ順", "10"),
            ("人気順", "14"),
            ("新着順", "16"),
            ("価格の安い順", "11"),
            ("価格の高い順", "12"),
            ("レビューの評価順", "13"),
            ("レビュー数の多い順", "15"),
        ],
    },
];

pub fn filters() -> Vec<FilterDef> {
    let mut fields: Vec<_> = TEXT
        .iter()
        .map(|&(id, label)| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        })
        .collect();
    fields.extend(LISTS.iter().map(|list| FilterDef::Select {
        id: list.id.into(),
        label: list.label.into(),
        options: list.pairs.iter().map(|(name, _)| (*name).into()).collect(),
    }));
    fields.extend(CHECK.iter().map(|&(id, label)| FilterDef::Select {
        id: id.into(),
        label: label.into(),
        options: vec!["指定なし".into(), "はい".into()],
    }));
    fields
}

fn search(q: &str, n: u32, filters: &[FilterValue]) -> String {
    let mut args = vec![];
    if !q.is_empty() {
        args.push(format!("word={}", encode(q)));
    }
    for &(key, _) in TEXT {
        let v = filter_text(filters, key).trim();
        if !v.is_empty() {
            args.push(format!("{key}={}", encode(v)));
        }
    }
    for group in LISTS {
        let selected = filter_text(filters, group.id);
        let (_, value) = group
            .pairs
            .iter()
            .find(|(s, _)| *s == selected)
            .unwrap_or(&group.pairs[0]);
        if !value.is_empty() {
            args.push(format!("{}={value}", group.id));
        }
    }
    for &(key, _) in CHECK {
        if filter_text(filters, key) == "はい" {
            args.push(format!("{key}=1"));
        }
    }
    args.push(format!("page={n}"));
    format!("{SITE}/search/result?{}", args.join("&"))
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("title/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = BookPage {
        books: vec![],
        has_next_page: false,
    };
    let url = match mode {
        "popular" if n != 1 => return Ok(page),
        "popular" => format!("{SITE}/search/purpose/ranking/all?period=daily&daily=all"),
        "latest" => format!("{SITE}/newrelease/?page={n}"),
        _ => search(q, n, filters),
    };
    let doc = document(&url)?;
    let (row, link, name, image) = if mode == "latest" {
        (
            "ul.title_list li.title_wrap",
            "div.thum_box a",
            "div.text_box p.title_name",
            "div.thum_box a img",
        )
    } else {
        (
            "li.search_result_box",
            "div.search_result_box_left a.title",
            "div.search_result_box_right_sec1 a.title",
            "div.search_result_box_left img",
        )
    };
    let mut seen = BTreeSet::new();
    for card in doc.select(row)? {
        let path = href(&card.select_first(link)?.ok_or(BAD)?)?;
        let collection = path
            .strip_prefix("title/")
            .ok_or(DENIED)?
            .split('/')
            .next()
            .ok_or(BAD)?;
        let key = format!("title/{}", decimal(collection)?);
        if !seen.insert(key.clone()) {
            continue;
        }
        let source = attr(&card, image, "data-src")?.or(attr(&card, image, "src")?);
        page.books.push(book(
            &key,
            &field(&card, name)?.ok_or(BAD)?,
            source.as_deref(),
        )?);
    }
    page.has_next_page = match mode {
        "popular" => false,
        "latest" => doc
            .select_first("div.pageSlider div.swiper-slide.selected + div.swiper-slide")?
            .is_some(),
        _ => doc.select_first("li.next:not(.nopage)")?.is_some(),
    };
    Ok(page)
}

fn load(path: &str, n: usize) -> ResultOf<(Node, String)> {
    let doc = document(&format!("{SITE}/{path}?page={n}&order=down"))?;
    let link = doc
        .select_first("section.brCramb a[href^='/title/']")?
        .ok_or(BAD)?;
    if href(&link)?.trim_end_matches('/') != path {
        return Err(DENIED.into());
    }
    let name = link.text().replace('　', " ");
    if name.trim().is_empty() {
        return Err(BAD.into());
    }
    Ok((doc, name.trim().to_owned()))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = load(path, 1)?;
    let authors = doc
        .select("div.title_details_author_name a")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(", ");
    let genres = doc
        .select("a.comic_mark_thum, div.category_line_f_r_l.genre_detail a")?
        .iter()
        .map(Node::text)
        .collect();
    let completed = field(&doc, "div.volume")?.is_some_and(|v| v.contains("完結"));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: (!authors.is_empty()).then_some(authors),
        description: field(&doc, "div#comic_description > p")?,
        cover_url: cover(attr(&doc, "div.thumBox img", "src")?.as_deref()),
        genres,
        status: Some(if completed { "Completed" } else { "Ongoing" }.into()),
    })
}

fn content_id(value: &str) -> ResultOf<&str> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(DENIED.into());
    }
    Ok(value)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let mut selected = None;
    let mut seen = BTreeSet::new();
    let mut last = 1;
    let mut current = 1;
    while current <= last {
        let (doc, title) = load(path, current)?;
        if selected.as_ref().is_some_and(|v| v != &title) {
            return Err(BAD.into());
        }
        for node in doc.select("div.pagination li a")? {
            let s = node.text();
            if !s.trim().is_empty() && s.trim().bytes().all(|b| b.is_ascii_digit()) {
                last = last.max(s.trim().parse::<usize>().map_err(|_| LIMIT)?);
            }
        }
        if last > 8 {
            return Err(LIMIT.into());
        }
        let rows = doc.select("ul.title_vol_vox_vols li")?;
        if rows.is_empty() {
            return Err(BAD.into());
        }
        for row in rows {
            let src = attr(&row, "div.thum_box img", "src")?.ok_or(BAD)?;
            let id = content_id(
                src.rsplit('/')
                    .next()
                    .and_then(|v| v.split_once('.'))
                    .ok_or(BAD)?
                    .0,
            )?;
            if !seen.insert(id.to_owned()) {
                return Err(BAD.into());
            }
            let viewer = row.select_first("div.title_vol_btn_box_w a[href*='browserviewer']")?;
            if let Some(link) = &viewer
                && href(link)?.trim_end_matches('/')
                    != format!("reader/browserviewer/content_id/{id}")
            {
                return Err(DENIED.into());
            }
            let free = viewer.is_some() || row.select_first("div.GA_free.free")?.is_some();
            if !free && row.select_first("div.GA_free")?.is_none() {
                continue;
            }
            let raw = field(&row, "h3.title_details_title_name_h2 a")?
                .ok_or(BAD)?
                .replace('　', " ");
            let label = raw
                .strip_prefix(&title)
                .map(|v| v.trim_matches([' ', ':', '：']))
                .filter(|v| !v.is_empty())
                .unwrap_or(&raw);
            let (key, label) = if free {
                (format!("f-{id}"), label.to_owned())
            } else {
                (format!("p-{id}"), format!("試し読み · {label}"))
            };
            page.chapters.push(chapter(path, &key, &label, None)?);
        }
        selected = Some(title);
        current += 1;
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    page.chapters.reverse();
    Ok(Index {
        page,
        publication: Publication::titled(&selected.ok_or(BAD)?),
    })
}

pub fn images(_: &Selection<'_>, key: &str) -> ResultOf<Images> {
    let id = key
        .strip_prefix("f-")
        .or_else(|| key.strip_prefix("p-"))
        .ok_or(DENIED)?;
    let viewer = format!(
        "{SITE}/reader/browserviewer/content_id/{}/",
        content_id(id)?
    );
    plain::pages(&viewer, &document(&viewer)?)
}
