//! Keiyoushi HentaiReadio.kt, Filters.kt and LikeMangas.kt, 79b9d048914d (Apache-2.0).
use mihon_illustrated::links::{absolute, path};
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", "all"),
        ("Completed", "complete"),
        ("Ongoing", "in-process"),
        ("Hiatus", "pause"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Latest update", "lastest-chap"),
        ("Top all", "top-manga"),
        ("Hot", "hot"),
        ("New", "lastest-manga"),
        ("Top month", "top-month"),
        ("Top week", "top-week"),
        ("Top day", "top-day"),
        ("Follow", "follow"),
        ("Comment", "comment"),
        ("Num. Chapter", "num-chap"),
        ("All genres", ""),
        ("Adult", "adult"),
        ("Action", "action"),
        ("Adaptation", "adaptation"),
        ("Adventure", "adventure"),
        ("Anime", "anime"),
        ("Comedy", "comedy"),
        ("Completed", "completed"),
        ("Cooking", "cooking"),
        ("Crime", "crime"),
        ("Crossdressing", "crossdressin"),
        ("Delinquents", "delinquents"),
        ("Demons", "demons"),
        ("Detective", "detective"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Game", "game"),
        ("Ghosts", "ghosts"),
        ("Hentai", "hentai"),
        ("Harem", "harem"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Magic", "magic"),
        ("Magical", "magical"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("Mecha", "mecha"),
        ("Medical", "medical"),
        ("Military", "military"),
        ("Moder", "moder"),
        ("Monsters", "monsters"),
        ("Music", "music"),
        ("Mystery", "mystery"),
        ("Office Workers", "office-workers"),
        ("One shot", "one-shot"),
        ("Philosophical", "philosophical"),
        ("Police", "police"),
        ("Reincarnation", "reincarnation"),
        ("Reverse", "reverse"),
        ("Reverse harem", "reverse-harem"),
        ("Romance", "romance"),
        ("Royal family", "royal-family"),
        ("Smut", "smut"),
        ("School Life", "school-life"),
        ("Sci-fi", "scifi"),
        ("Seinen", "seinen"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Slice of Life", "slice-of-life"),
        ("Sports", "sports"),
        ("Super power", "super-power"),
        ("Superhero", "superhero"),
        ("Supernatural", "supernatural"),
        ("Survival", "survival"),
        ("Thriller", "thriller"),
        ("Time Travel", "time-travel"),
        ("Tragedy", "tragedy"),
        ("Vampire", "vampire"),
        ("Villainess", "villainess"),
        ("Webtoons", "webtoons"),
        ("Yaoi", "yaoi"),
        ("Yuri", "yuri"),
        ("Zombies", "zombies"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All genres", ""),
        ("Adult", "adult"),
        ("Action", "action"),
        ("Adaptation", "adaptation"),
        ("Adventure", "adventure"),
        ("Anime", "anime"),
        ("Comedy", "comedy"),
        ("Completed", "completed"),
        ("Cooking", "cooking"),
        ("Crime", "crime"),
        ("Crossdressing", "crossdressin"),
        ("Delinquents", "delinquents"),
        ("Demons", "demons"),
        ("Detective", "detective"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Game", "game"),
        ("Ghosts", "ghosts"),
        ("Hentai", "hentai"),
        ("Harem", "harem"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Magic", "magic"),
        ("Magical", "magical"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("Mecha", "mecha"),
        ("Medical", "medical"),
        ("Military", "military"),
        ("Moder", "moder"),
        ("Monsters", "monsters"),
        ("Music", "music"),
        ("Mystery", "mystery"),
        ("Office Workers", "office-workers"),
        ("One shot", "one-shot"),
        ("Philosophical", "philosophical"),
        ("Police", "police"),
        ("Reincarnation", "reincarnation"),
        ("Reverse", "reverse"),
        ("Reverse harem", "reverse-harem"),
        ("Romance", "romance"),
        ("Royal family", "royal-family"),
        ("Smut", "smut"),
        ("School Life", "school-life"),
        ("Sci-fi", "scifi"),
        ("Seinen", "seinen"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Slice of Life", "slice-of-life"),
        ("Sports", "sports"),
        ("Super power", "super-power"),
        ("Superhero", "superhero"),
        ("Supernatural", "supernatural"),
        ("Survival", "survival"),
        ("Thriller", "thriller"),
        ("Time Travel", "time-travel"),
        ("Tragedy", "tragedy"),
        ("Vampire", "vampire"),
        ("Villainess", "villainess"),
        ("Webtoons", "webtoons"),
        ("Yaoi", "yaoi"),
        ("Yuri", "yuri"),
        ("Zombies", "zombies"),
    ],
};

fn like(site: &Site) -> bool {
    site.id.ends_with(".likemangas")
}

fn url(
    site: &Site,
    listing: &str,
    q: &str,
    page: u32,
    filters: &[FilterValue],
) -> ResultOf<String> {
    let sort = match listing {
        "popular" => "top-manga",
        "latest" => "lastest-chap",
        _ => SORT.selected(filters)?.unwrap_or("lastest-chap"),
    };
    let status = STATUS.selected(filters)?.unwrap_or("all");
    let base = site.base();
    if like(site) {
        let mut params = vec![];
        if !q.is_empty() {
            params.push(format!("keyword={}", enc(q)));
        }
        if status != "all" {
            params.push(format!("status={}", enc(status)));
        }
        let area = if params.is_empty() { "hot" } else { "search" };
        params.push(format!("sortby={sort}&page={page}"));
        Ok(format!("{base}/{area}?{}", params.join("&")))
    } else {
        let mut url = format!("{base}/?act=search");
        if !q.is_empty() {
            url.push_str(&format!("&f%5Bkeyword%5D={}", enc(q)));
        }
        url.push_str(&format!("&f%5Bstatus%5D={status}&f%5Bsortby%5D={sort}"));
        if let Some(g) = GENRE.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&f%5Bgenres%5D={}", enc(g)));
        }
        Ok(format!("{url}&pageNum={page}"))
    }
}

fn series(site: &Site, key: &str) -> ResultOf<Node> {
    let id = if like(site) {
        key.strip_prefix("comic/").ok_or(DENIED)?
    } else {
        key
    };
    if id.is_empty() || id.contains(['/', '?', ':']) {
        return Err(DENIED.into());
    }
    safe_path(id)?;
    let suffix = if like(site) { "" } else { "/" };
    Node::parse(&get(&format!("{}/{key}{suffix}", site.base()))?)
}

fn link(site: &Site, row: &Node, base: &str) -> ResultOf<String> {
    let href = row.attr("href").ok_or(INVALID)?;
    path(site, base, &href)
}

fn append(site: &Site, work: &str, rows: &[Node], out: &mut Vec<ChapterItem>) -> ResultOf<()> {
    for row in rows {
        let a = row.select_first("a")?.ok_or(INVALID)?;
        let mut route = link(site, &a, work)?;
        if like(site) {
            let id = route
                .strip_prefix(&format!("{work}/"))
                .and_then(|s| s.split('/').next())
                .filter(|s| !s.is_empty())
                .ok_or(DENIED)?;
            route = format!("{work}/{id}");
        }
        out.push(ChapterItem {
            key: chapter_key(work, &route),
            title: a.text(),
            number: None,
            date_upload: None,
        });
    }
    Ok(())
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut items = vec![STATUS.definition(), SORT.definition()];
        if !like(self.site()) {
            items.push(GENRE.definition());
        }
        items
    }

    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let site = self.site();
        let doc = Node::parse(&get(&url(site, listing, q, page, filters)?)?)?;
        let mut books = vec![];
        for card in doc.select("div.card")? {
            if card.select_first(".jtip")?.is_none() {
                continue;
            }
            let a = card.select_first(".title-manga a")?.ok_or(INVALID)?;
            let route = link(site, &a, "")?;
            let key = if like(site) {
                let id = route
                    .strip_prefix("comic/")
                    .and_then(|s| s.split('/').next())
                    .ok_or(INVALID)?;
                format!("comic/{id}")
            } else {
                route.split('/').next().ok_or(INVALID)?.into()
            };
            let cover_url = card
                .select_first("img.card-img-top")?
                .and_then(|i| i.attr("src"))
                .and_then(|s| absolute(site, "", &s).ok());
            books.push(BookItem {
                key,
                title: a.text(),
                author: None,
                cover_url,
            });
        }
        let has_next_page = doc
            .select("ul.pagination li.page-item a.page-link")?
            .iter()
            .any(|n| n.text().contains('»'));
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = series(self.site(), key)?;
        let cover_url = doc
            .select_first(".col-image img")?
            .and_then(|n| n.attr("src"))
            .and_then(|s| absolute(self.site(), key, &s).ok());
        Ok(BookDetails {
            key: key.into(),
            title: doc.select_first("h1.title-detail")?.ok_or(INVALID)?.text(),
            cover_url,
            author: doc
                .select_first(".author p.col-8")?
                .map(|n| n.text())
                .filter(|s| !s.to_lowercase().contains("updating")),
            status: doc.select_first(".status p.col-8")?.map(|n| n.text()),
            description: doc.select_first("#summary_shortened")?.map(|n| n.text()),
            genres: doc
                .select(".kind p.col-8 a")?
                .iter()
                .map(Node::text)
                .collect(),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let site = self.site();
        let doc = series(site, key)?;
        let mut items = vec![];
        if like(site)
            && let Some(id) = doc
                .select_first("#title-detail-manga")?
                .and_then(|n| n.attr("data-manga"))
                .filter(|s| !s.is_empty())
        {
            for page in 1..=10 {
                let url = format!(
                    "{}/ajax/load_list_chapter?manga_id={}&page_num={page}",
                    site.base(),
                    enc(&id)
                );
                let data: serde_json::Value =
                    serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
                let rows = Node::parse(data["list_chap"].as_str().ok_or(INVALID)?)?
                    .select("li.wp-manga-chapter")?;
                append(site, key, &rows, &mut items)?;
                if rows.len() < 50 {
                    break;
                }
                if page == 10 {
                    return Err(LIMIT.into());
                }
            }
        }
        if items.is_empty() {
            let rows = doc.select("ul#list_chapter_id_detail li.wp-manga-chapter, ul.version-chap li.wp-manga-chapter")?;
            append(site, key, &rows, &mut items)?;
        }
        items.reverse();
        Ok(items)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        let route = key.split_once("/chapter/").ok_or(DENIED)?.1;
        let doc = Node::parse(&get(&format!("{}/{route}", self.site().base()))?)?;
        doc.select(".page-chapter img")?
            .iter()
            .map(|img| {
                let raw = img
                    .attr("data-src")
                    .filter(|s| !s.is_empty())
                    .or_else(|| img.attr("src"))
                    .ok_or(INVALID)?;
                absolute(self.site(), route, &raw)
            })
            .collect()
    }
}
