// Adapted from IReader-extensions, sources/ar/sunovels.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "ar";
    const ID: &'static str = "org.omnira.ar.sunovels";
    const VERSION: u32 = 3;
    const NAME: &'static str = "Sunovels";
    const BASE: &'static str = "https://sunovels.com";
    const DESCRIPTION: &'static str = "روايات عربية مترجمة";
    const PAGES: &'static [Action] = DETAILS;

    fn filters() -> Vec<FilterDef> {
        vec![
            select("status", "الحالة", &["الكل", "مكتمل", "جديد", "مستمر"]),
            select(
                "category",
                "التصنيف",
                &[
                    "الكل",
                    "Wuxia",
                    "Xianxia",
                    "XUANHUAN",
                    "أصلية",
                    "أكشن",
                    "إثارة",
                    "إنتقال الى عالم أخر",
                    "إيتشي",
                    "الخيال العلمي",
                    "بوليسي",
                    "تاريخي",
                    "تقمص شخصيات",
                    "جريمة",
                    "جوسى",
                    "حريم",
                    "حياة مدرسية",
                    "خارقة للطبيعة",
                    "خيالي",
                    "دراما",
                    "رعب",
                    "رومانسي",
                    "سحر",
                    "سينن",
                    "شريحة من الحياة",
                    "شونين",
                    "غموض",
                    "فنون القتال",
                    "قوى خارقة",
                    "كوميدى",
                    "مأساوي",
                    "ما بعد الكارثة",
                    "مغامرة",
                    "ميكا",
                    "ناضج",
                    "نفسي",
                    "فانتازيا",
                    "رياضة",
                    "ابراج",
                    "الالهة",
                    "شياطين",
                    "السفر عبر الزمن",
                    "رواية صينية",
                    "رواية ويب",
                    "لايت نوفل",
                    "كوري",
                    "+18",
                    "إيسكاي",
                    "ياباني",
                    "مؤلفة",
                ],
            ),
        ]
    }

    fn cover(raw: &str) -> Option<String> {
        let url = Self::key(raw).ok()?;
        (!url.split('?').next()?.ends_with("/placeholder.gif")).then_some(url)
    }

    fn catalog(_: &str, n: u32, query: Option<&str>, fields: &[FilterValue]) -> R<BookPage> {
        let href = if let Some(q) = query {
            if n != 1 {
                return Err(INVALID.into());
            }
            format!("/search?title={}", encode(q).replace("%20", "+"))
        } else {
            let mut url = format!("/library?page={}", n - 1);
            if let Some(genre) = choice(fields, "category").filter(|v| *v != "الكل") {
                url.push_str(&format!("&category={}", encode(genre).replace("%20", "+")));
            }
            match choice(fields, "status") {
                Some("مكتمل") => url.push_str("&status=Completed"),
                Some("جديد") => url.push_str("&status=New"),
                Some("مستمر") => url.push_str("&status=Ongoing"),
                _ => {}
            }
            url
        };
        let html = Self::get(&href)?.body;
        let mut books = cards::<Self>(
            &html,
            "li.list-item a[href*='/novel/']",
            "",
            "h4, h3",
            "img",
        )?;
        let doc = Node::parse(&html)?;
        // Some list images contain only a placeholder. Public hydration data
        // binds each actual cover to a novel path, independent of list order.
        if books.iter().any(|b| b.cover_url.is_none()) {
            let mut covers = std::collections::BTreeMap::new();
            for script in doc.select("script")? {
                let text = script.outer_html().replace("\\\"", "\"");
                for part in text.split("\"href\"").skip(1).take(512) {
                    let Some((href, tail)) = string_field(part) else {
                        continue;
                    };
                    let row = tail.split('}').next().unwrap_or_default();
                    if href.starts_with("/novel/")
                        && let Some((prior, rest)) = row.split_once("\"src\"")
                        && prior.chars().take(201).count() <= 200
                        && let Some((file, _)) = string_field(rest)
                        && file.starts_with("/uploads/")
                        && let Ok(key) = Self::key(href)
                        && let Some(art) = Self::cover(file)
                    {
                        covers.insert(key, art);
                    }
                }
            }
            for book in &mut books {
                if book.cover_url.is_none() {
                    book.cover_url = covers.get(&book.key).cloned();
                }
            }
        }
        let more = query.is_none()
            && doc
                .select_first("ul.pagination li.next:not(.disabled) a[aria-disabled=false]")?
                .is_some();
        Ok(book_page(books, more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        segment(path(key, Self::BASE, "/novel/")?)?;
        let doc = Node::parse(html)?;
        let raw = attr(&doc, "meta[property='og:title']", "content")?.ok_or(INVALID)?;
        let name = raw.strip_prefix("رواية ").unwrap_or(&raw);
        let title = name
            .rsplit_once(' ')
            .filter(|(_, s)| digits(s))
            .map_or(name, |(t, _)| t);
        Ok(BookDetails {
            key: key.into(),
            title: required(title)?,
            author: None,
            description: attr(&doc, "meta[name=description]", "content")?,
            cover_url: artwork::<Self>(&doc, "meta[property='og:image']")?,
            genres: values(&doc, "a[href*='category']")?,
            status: status(&doc.text()),
        })
    }

    fn chapters(key: &str, n: u32) -> R<ChapterPage> {
        let slug = segment(path(key, Self::BASE, "/novel/")?)?;
        let load = |i| Self::get(&format!("/novel/{slug}?activeTab=chapters&page={i}"));
        let first = load(0)?;
        let doc = Node::parse(&first.body)?;
        let total = values(&doc, "ul.pagination a[aria-label^=Page]")?
            .iter()
            .filter_map(|s| s.parse::<u32>().ok())
            .max()
            .unwrap_or(1);
        if total > 100 || n > total {
            return Err(LIMIT.into());
        }
        let mut rows = chapter_rows(&first.body, key)?;
        let descending = matches!(
            (rows.first().and_then(|c| c.number), rows.last().and_then(|c| c.number)),
            (Some(first), Some(last)) if first > last
        );
        let page = if descending { total - n } else { n - 1 };
        if page > 0 {
            let next = load(page)?;
            if text(
                &Node::parse(&next.body)?,
                "ul.pagination a[aria-current=page]",
            )?
            .is_some_and(|label| label.parse::<u32>() != Ok(page + 1))
            {
                return Err(OFFLINE.into());
            }
            let first_keys = rows.iter().map(|c| &c.key).collect::<BTreeSet<_>>();
            let other = chapter_rows(&next.body, key)?;
            if other.iter().all(|c| first_keys.contains(&c.key)) {
                return Err(OFFLINE.into());
            }
            rows = other;
        }
        rows.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        chapter_page(rows, n < total)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        if !path(key, Self::BASE, "/novel/")?.contains('/') {
            return Err(INVALID.into());
        }
        let doc = reader_document(&Self::get(key)?.body)?;
        // The primary container can contain only a site notice. Try the
        // older layout in the same document before adding the title.
        for selector in ["div.chapter-content", "section.page-in.content-wrap"] {
            let Some(root) = doc.select_first(selector)? else {
                continue;
            };
            let mut pages =
                project::<Self>(key, &root.outer_html(), ".d-none, nav, script, style, h2")?;
            pages.retain(|p| {
                !matches!(p, Part::Text { text } if text.contains("شمس الروايات")
                    || text.to_ascii_lowercase().contains("tahtoh") || text.starts_with('©'))
            });
            if !pages.is_empty() {
                return with_title(pages, text(&doc, "h2")?);
            }
        }
        Err(OFFLINE.into())
    }
}
fn string_field(raw: &str) -> Option<(&str, &str)> {
    raw.trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?
        .split_once('"')
}

fn chapter_rows(html: &str, key: &str) -> R<Vec<ChapterItem>> {
    let prefix = format!("{}/", key.trim_end_matches('/'));
    let fields = [("", "href"), ("", "title"), ("strong.chapter-title", "")];
    let mut chapters = Vec::new();
    for row in utilities::html_rows(html, "ul.chaptersList a[href]", &fields, 10_000)? {
        let Ok(url) = Novel::key(field(&row, 0)) else {
            continue;
        };
        let Some(tail) = url.strip_prefix(&prefix) else {
            continue;
        };
        let Some(title) = optional(field(&row, 1)).or_else(|| optional(field(&row, 2))) else {
            continue;
        };
        let path = tail
            .split('?')
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        if path.is_empty() {
            continue;
        }
        let n = path
            .rsplit('/')
            .next()
            .and_then(number)
            .or_else(|| first_number(&title));
        chapters.push(ChapterItem {
            key: url,
            title,
            number: n,
            date_upload: None,
        });
    }
    Ok(chapters)
}

export_extended_source!(Source<Novel>, ireader_ids = [42, 4644508340445345656]);
