// Adapted from IReader-extensions, sources/ar/kolnovel.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "ar";
    const ID: &'static str = "org.omnira.ar.kolnovel";
    const VERSION: u32 = 4;
    const NAME: &'static str = "KolNovel";
    const BASE: &'static str = "https://kolnovel.com";
    const DESCRIPTION: &'static str = "ملوك الروايات";
    const PAGES: &'static [Action] = DETAILS;
    const FEEDS: &'static [(&'static str, &'static str)] =
        &[("latest", "الأحدث"), ("popular", "الأكثر شعبية")];

    fn filters() -> Vec<FilterDef> {
        vec![select("sort", "الترتيب", &["الأحدث", "الأكثر شعبية"])]
    }

    fn catalog(feed: &str, n: u32, query: Option<&str>, fields: &[FilterValue]) -> R<BookPage> {
        let path = if let Some(q) = query {
            format!("/?s={}&paged={n}", encode(q))
        } else {
            let order = match choice(fields, "sort") {
                Some("الأكثر شعبية") => "popular",
                None if feed == "popular" => "popular",
                _ => "update",
            };
            format!("/series/?order={order}&paged={n}")
        };
        let html = Self::get(&path)?.body;
        let titles =
            "h3[itemprop=headline] a, h2[itemprop=headline] a, .mdinfo h2 a, h3 a, .post-title a";
        let mut books = cards::<Self>(
            &html,
            "article.kol-series-archive__item, article.kol-search__item, article.maindet, .kol-home-update-row",
            titles,
            titles,
            "img",
        )?;
        if books.is_empty() {
            books = cards::<Self>(&html, "a[href*='/series/']", "", "", "img")?;
        }
        books.retain_mut(|item| {
            let Some(slug) = series_slug(&item.key) else {
                return false;
            };
            item.key = format!("{}/series/{slug}/", Self::BASE);
            true
        });
        let nav = text(
            &Node::parse(&html)?,
            "nav.kol-series-archive__pagination, nav.kol-search__pagination, nav[aria-label*='صفح']",
        )?;
        let page_after = |marker: &str| {
            let (_, tail) = nav.as_deref()?.split_once(marker)?;
            tail.trim_start()
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse::<u32>()
                .ok()
        };
        let current = page_after("صفحة").unwrap_or(n);
        let next = page_after("من").map_or(books.len() >= 20, |v| v > current);
        Ok(book_page(books, next))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        let mut result = details::<Self>(
            key,
            html,
            Info {
                title: "h1.kol-series-dossier__title, h1.kol-series-editorial__title, .post-title h1, h1",
                cover: ".kol-series-dossier__cover img, .kol-series-editorial__cover img, .summary_image img",
                summary: ".kol-series-dossier__prose, .kol-series-editorial__prose, .summary__content, .description-summary",
                author: ".kol-series-dossier__byline a, .kol-series-editorial__byline a, .author a, .summary-content .author",
                genres: ".kol-series-dossier__genres a, .kol-series-editorial__genres a, .genres-content a, .wp-manga-genres a",
                state: ".kol-series-dossier__ledger-status dd, .kol-series-editorial__quick-fact--status dd, .post-status .summary-content",
            },
        )?;
        if result.title.to_lowercase().contains("loading") {
            return Err(OFFLINE.into());
        }
        if result.cover_url.is_none() {
            result.cover_url = artwork::<Self>(&Node::parse(html)?, "meta[property='og:image']")?;
        }
        Ok(result)
    }

    fn chapters(key: &str, n: u32) -> R<ChapterPage> {
        let slug = series_slug(key).ok_or(INVALID)?;
        let url = format!(
            "/series/{slug}/?chapter_volume=__kol_all__&chapter_search=&chapter_order=oldest&chapter_page={n}",
        );
        let html = Self::get(&url)?.body;
        let doc = Node::parse(&html)?;
        let primary = "li.kol-series-chapter[data-kol-chapter-row]";
        let selector = if doc.select_first(primary)?.is_some() {
            primary
        } else {
            "li[data-id]"
        };
        let link = "a.kol-series-chapter__link";
        let fallback = "a[href*='/shaag'], a[href*='/chapter/']";
        let fields = [
            (link, "href"),
            (link, ""),
            (".kol-series-chapter__number", ""),
            ("[data-kol-chapter-number]", "data-kol-chapter-number"),
            (".kol-series-chapter__title-copy", ""),
            ("time.kol-series-chapter__date", "datetime"),
            (fallback, "href"),
            (fallback, ""),
        ];
        let rows = utilities::html_rows(&html, selector, &fields, 512)?;
        let mut chapters = Vec::new();
        let mut times = Vec::new();
        for row in rows {
            let link_index = if field(&row, 0).is_empty() { 6 } else { 0 };
            if field(&row, link_index).is_empty() {
                continue;
            }
            let key = Self::key(field(&row, link_index))?;
            let label = optional(field(&row, 2))
                .or_else(|| optional(field(&row, 3)).map(|v| format!("فصل {v}")));
            let title =
                optional(field(&row, 4)).filter(|s| !matches!(s.as_str(), "—" | "-" | "–" | "ـ"));
            let title = [label, title]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" - ");
            let Some(title) = optional(&title).or_else(|| optional(field(&row, link_index + 1)))
            else {
                continue;
            };
            let order = number(field(&row, 3))
                .or_else(|| first_number(field(&row, 2)))
                .or_else(|| {
                    let name = title.to_ascii_lowercase();
                    name.split_once("فصل ")
                        .or_else(|| name.split_once("chapter "))
                        .and_then(|(_, tail)| first_number(tail))
                })
                .or_else(|| first_number(&title));
            chapters.push(ChapterItem {
                key,
                title,
                number: order,
                date_upload: None,
            });
            times.push(field(&row, 5).to_owned());
        }
        dates(&mut chapters, &times, None)?;
        ordered(&mut chapters);
        let pages = attr(&doc, "[data-kol-volume-pages]", "data-kol-volume-pages")?
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|p| *p > 0);
        let more = pages.map_or(chapters.len() >= 24, |p| p > n);
        chapter_page(chapters, more)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let mut pages = body::<Self>(
            key,
            &Self::get(key)?.body,
            &[
                "#kol_content",
                ".epcontent",
                ".reading-content",
                ".text-left",
                ".chapter-content",
                ".entry-content",
            ],
            "",
            "nav, .ad, .adsbygoogle, .comments-area",
        )?;
        pages.retain(|part| !matches!(part, Part::Text { text }
            if text.starts_with("PDF") || text.starts_with("اخبار") || text.contains("ادعم الرواية")
        ));
        Ok(pages)
    }
}

fn series_slug(key: &str) -> Option<&str> {
    let base = key.split('?').next()?;
    segment(path(base, Novel::BASE, "/series/").ok()?).ok()
}

export_extended_source!(Source<Novel>, ireader_ids = [1070515268391361388]);
