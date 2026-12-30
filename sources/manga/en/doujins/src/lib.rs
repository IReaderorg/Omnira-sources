//! Doujins anonymous gallery reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.doujins",
    name: "Doujins",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://doujins.com"],
    description: "Doujins public folders, series and chronological releases.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Newest First", ""),
        ("Oldest First", "created_at"),
        ("Alphabetical", "name"),
        ("Rating", "-cached_score"),
        ("Popularity", "-cached_views"),
    ],
};
const PERIOD: Select<'static> = Select {
    id: "period",
    label: "Period",
    options: &[
        ("This Month", "top"),
        ("This Year", "top/year"),
        ("All Time", "top/all"),
    ],
};
const SERIES: Select<'static> = Select {
    id: "series",
    label: "Series",
    options: &[
        ("None", ""),
        ("Doujins - Original Series", "doujins-original-series-19934"),
        ("Hentai Magazine Chapters", "hentai-magazine-chapters-2766"),
        ("Hentai Manga", "hentai-manga-19"),
        ("Fate Grand Order", "fate-grand-order-doujins-28615"),
        ("CG Sets - Original Series", "cg-sets-original-series-14865"),
        ("Touhou", "touhou-doujins-7748"),
        ("Naruto", "naruto-doujins-5761"),
        ("Kantai Collection", "kantai-collection-doujins-22720"),
        ("Hentai Game CG-Sets", "hentai-game-cg-sets-2422"),
        ("One Piece", "one-piece-doujins-6080"),
        ("Granblue Fantasy", "granblue-fantasy-doujins-28177"),
        ("Azur Lane", "azur-lane-doujins-34298"),
        ("Sword Art Online", "sword-art-online-doujins-7246"),
        ("Idolmaster", "idolmaster-4281"),
        ("My Hero Academia", "my-hero-academia-doujins-28744"),
        ("Love Live", "love-live-doujins-21865"),
        ("Pokemon", "pokemon-doujins-6393"),
        ("Dragon Ball", "dragon-ball-doujins-1238"),
        ("CGs - Mixed Series", "cgs-mixed-series-35311"),
        ("Doujins - Mixed Series", "doujins-mixed-series-20091"),
        (
            "Hentai Magazine Chapters - Super-Shorts",
            "hentai-magazine-chapters-super-shorts-19933",
        ),
    ],
};
fn latest(page: u32) -> ResultOf<BookPage> {
    let now = time::origin_date(&response(&format!("{}/top/month", SITE.base()))?)?;
    let until =
        (now.div_euclid(86400000) + 1 - 3 * i64::from(page.checked_sub(1).ok_or(INVALID)?)) * 86400;
    let from = until - 3 * 86400;
    let data: Value =
        serde_json::from_str(&ajax(&SITE, &format!("/folders?start={from}&end={until}"))?)
            .map_err(|_| INVALID)?;
    let mut books = vec![];
    for row in data["folders"].as_array().ok_or(INVALID)? {
        let key = links::path(&SITE, "", row["link"].as_str().ok_or(INVALID)?)?;
        books.push(BookItem {
            key,
            title: row["name"].as_str().ok_or(INVALID)?.into(),
            author: row["artistList"].as_str().map(String::from),
            cover_url: row["thumbnail2"].as_str().and_then(|s| SITE.image(s).ok()),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: true,
    })
}
fn folder(key: &str) -> ResultOf<Node> {
    safe_path(key)?;
    if key.contains(['?', ':']) || key.starts_with('/') {
        return Err(DENIED.into());
    }
    let d = Node::parse(&get(&format!("{}/{key}", SITE.base()))?)?;
    if d.select_first(".premium-folder")?.is_some() {
        return Err("source.subscription".into());
    }
    if d.select_first(".folder-title a")?.is_none() {
        return Err(DENIED.into());
    }
    Ok(d)
}
fn published(s: &str) -> Option<i64> {
    let mut chunks = s.split_whitespace();
    let m = chunks.next()?;
    let day = chunks
        .next()?
        .trim_end_matches(',')
        .trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let y = chunks.next()?;
    time::month_day_year(&format!("{m} {day}, {y}"))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![SERIES.definition(), PERIOD.definition(), SORT.definition()]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if list == "latest" {
            return latest(page);
        }
        let sort = SORT.selected(f)?.unwrap_or("");
        let path = if list == "popular" {
            "top/month".into()
        } else if !q.is_empty() {
            format!("searches?words={}&page={page}&sort={sort}", enc(q))
        } else if let Some(s) = SERIES.selected(f)?.filter(|v| !v.is_empty()) {
            format!("{s}?sort={sort}")
        } else {
            PERIOD.selected(f)?.unwrap_or("top").to_owned()
        };
        let d = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        let mut books = vec![];
        for a in d.select(
            "div:not(.premium-folder) > .thumbnail-doujin a.gallery-visited-from-favorites",
        )? {
            let key = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            let cover_url = a
                .select_first("img")?
                .and_then(|n| n.attr("srcset"))
                .and_then(|s| {
                    links::absolute(
                        &SITE,
                        &path,
                        s.split(',').next()?.split_whitespace().next()?,
                    )
                    .ok()
                });
            books.push(BookItem {
                key,
                title: a.select_first("div.title .text")?.ok_or(INVALID)?.text(),
                cover_url,
                author: None,
            });
        }
        let has_next_page = !q.is_empty()
            && d.select_first(".pagination li.page-item:last-child:not(.disabled)")?
                .is_some();
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = folder(key)?;
        let title = d.select(".folder-title a")?.last().ok_or(INVALID)?.text();
        let authors = d
            .select(".gallery-artist a")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        let description = d
            .select("div.folder-message")?
            .iter()
            .map(|n| n.text())
            .find(|s| s.contains("Translated"));
        Ok(BookDetails {
            key: key.into(),
            title,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            description,
            genres: d.select(".tag-area a")?.iter().map(|n| n.text()).collect(),
            cover_url: None,
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let d = folder(key)?;
        if d.select_first(".doujin[data-file]")?.is_none() {
            return Err(DENIED.into());
        }
        let date_upload = d
            .select_first(".text-md-right.text-sm-left > .folder-message")?
            .and_then(|n| published(&n.text()));
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: "Chapter".into(),
            number: None,
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "1") {
            return Err(DENIED.into());
        }
        folder(key)?
            .select(".doujin")?
            .into_iter()
            .map(|n| {
                let value = n.attr("data-file").ok_or(DENIED)?;
                links::absolute(&SITE, key, &value.replace("&amp;", "&"))
            })
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
