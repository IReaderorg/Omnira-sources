//! SilentQuill. See NOTICE.
use mihon_flight::Models;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
static SITE: Site = Site {
    id: "org.omnira.en.silentquill",
    name: "SilentQuill",
    lang: "en",
    origins: &["https://silentquill.net"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "SilentQuill series and public chapter reader.",
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genres",
    options: &[
        ("All", ""),
        ("Comedy", "comedy"),
        ("Fantasy", "fantasy"),
        ("Romance", "romance"),
        ("School Life", "school-life"),
        ("Shounen", "shounen"),
        ("Harem", "harem"),
        ("Ecchi", "ecchi"),
        ("Action", "action"),
        ("Seinen", "seinen"),
        ("Adventure", "adventure"),
        ("Drama", "drama"),
        ("Completed", "completed"),
        ("Adult", "adult"),
        ("Slice of Life", "slice-of-life"),
        ("Erotica", "erotica"),
        ("isekai", "isekai"),
        ("Mature", "mature"),
        ("Supernatural", "supernatural"),
        ("Mystery", "mystery"),
        ("Psychological", "psychological"),
        ("Sexual Violence", "sexual-violence"),
        ("Demons", "demons"),
        ("Magic", "magic"),
        ("Sci-fi", "sci-fi"),
        ("Adaptation", "adaptation"),
        ("Gender Bender", "gender-bender"),
        ("Gyaru", "gyaru"),
        ("Monsters", "monsters"),
        ("Reincarnation", "reincarnation"),
        ("Sports", "sports"),
        ("Tragedy", "tragedy"),
        ("Web Comic", "web-comic"),
        ("Ghosts", "ghosts"),
        ("Gore", "gore"),
        ("Horror", "horror"),
        ("Josei", "josei"),
        ("Monster Girls", "monster-girls"),
        ("One-shot", "one-shot"),
        ("Shoujo", "shoujo"),
        ("Survival", "survival"),
        ("Zombies", "zombies"),
        ("Aliens", "aliens"),
        ("Delinquents", "delinquents"),
        ("Full Color", "full-color"),
        ("Genderswap", "genderswap"),
        ("Girls' Love", "girls-love"),
        ("Hentai", "hentai"),
        ("Historical", "historical"),
        ("Martial Arts", "martial-arts"),
        ("Mecha", "mecha"),
        ("Myster", "myster"),
        ("Smut", "smut"),
        ("Suggestive", "suggestive"),
        ("Thriller", "thriller"),
        ("Video Games", "video-games"),
    ],
};
#[derive(Default)]
struct Provider;
fn slug(key: &str) -> ResultOf<&str> {
    safe_path(key)?;
    if key.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Ok(key)
}
fn stream(p: &str) -> ResultOf<Models> {
    Models::rows(&component_stream(&format!("{}/{p}", SITE.base()))?)
}
fn find(v: &Value, f: impl Fn(&Value) -> bool) -> Option<&Value> {
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        if f(v) {
            return Some(v);
        }
        match v {
            Value::Object(map) => stack.extend(map.values().rev()),
            Value::Array(a) => stack.extend(a.iter().rev()),
            _ => {}
        }
    }
    None
}
fn series(key: &str) -> ResultOf<HostHttpResponse> {
    response(&format!("{}/series/{}/", SITE.base(), slug(key)?))
}
fn relative(now: Option<i64>, s: &str) -> Option<i64> {
    let mut words = s.split_whitespace();
    let amount = words.find_map(|w| w.parse::<i64>().ok())?;
    let ms = match words.next()?.trim_end_matches('s') {
        "minute" => 60_000,
        "hour" => 3_600_000,
        "day" => 86_400_000,
        "week" => 604_800_000,
        _ => return None,
    };
    now?.checked_sub(amount.checked_mul(ms)?)
}
fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let response = series(key)?;
    let now = time::origin_date(&response).ok();
    let doc = Node::parse(&response.body)?;
    let data = Models::document(&doc)?
        .select(|v| v[0].get("chapter_no").is_some() && v[0].get("slug").is_some())?;
    let mut out = vec![];
    for ch in data.as_array().ok_or(INVALID)? {
        let slug = slug(ch["slug"].as_str().ok_or(INVALID)?)?;
        let no = ch["chapter_no"].as_str().ok_or(INVALID)?;
        let number = no
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .next()
            .and_then(|s| s.parse::<f32>().ok());
        let id = ch["id"].as_u64().ok_or(INVALID)?.to_string();
        let date_upload = ch["time_ago"].as_str().and_then(|v| relative(now, v));
        out.push((
            ChapterItem {
                key: chapter_key(key, &id),
                title: format!("Chapter {no}"),
                number,
                date_upload,
            },
            slug.to_string(),
        ));
    }
    out.sort_by(|a, b| {
        a.0.number
            .unwrap_or(-1.)
            .total_cmp(&b.0.number.unwrap_or(-1.))
    });
    Ok(out)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![STATUS.definition(), GENRE.definition()]
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 || page == u32::MAX {
            return Err(INVALID.into());
        }
        let popular = listing == "popular";
        let mut path = String::new();
        if popular {
            if page != 1 {
                return Err(UNSUPPORTED.into());
            }
        } else {
            path.push_str("search/?");
            if listing == "search" {
                for f in [STATUS, GENRE] {
                    if let Some(val) = f.selected(fields)?.filter(|v| !v.is_empty()) {
                        path.push_str(&format!("{}={val}&", f.id));
                    }
                }
            }
            path.push_str(&format!("q={}&page={page}", enc(q)));
        }
        let models = stream(&path)?;
        let grid = if popular { "grid-cols-4" } else { "grid-cols" };
        let data = models.select(|v| {
            v["className"].as_str().is_some_and(|s| s.contains(grid)) && v.get("children").is_some()
        })?;
        let mut books = vec![];
        for card in data["children"].as_array().ok_or(INVALID)? {
            let img =
                find(card, |v| v["src"].is_string() && v["alt"].is_string()).ok_or(INVALID)?;
            let href = find(card, |v| v["href"].is_string())
                .and_then(|v| v["href"].as_str())
                .ok_or(INVALID)?;
            let key = slug(
                href.strip_prefix("/series/")
                    .ok_or(DENIED)?
                    .trim_end_matches('/'),
            )?;
            books.push(BookItem {
                key: key.into(),
                title: img["alt"].as_str().ok_or(INVALID)?.into(),
                author: None,
                cover_url: img["src"].as_str().and_then(|v| SITE.image(v).ok()),
            });
        }
        let next = (page + 1).to_string();
        let has_next_page = !popular
            && models
                .select(|v| {
                    v["href"].as_str().is_some_and(|s| {
                        s.split(['?', '&'])
                            .any(|arg| arg.strip_prefix("page=") == Some(next.as_str()))
                    })
                })
                .is_ok();
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = Node::parse(&series(key)?.body)?;
        let author = doc
            .select_first("p.mt-2.text-sm.text-ink-dim")?
            .map(|v| v.text().split(" · art by ").next().unwrap_or("").into());
        let tags = doc.select("a[href^='/search/?genre=']")?;
        let status = doc
            .select("dt")?
            .iter()
            .zip(doc.select("dt + dd")?)
            .find(|(dt, _)| dt.text() == "Status")
            .map(|v| v.1.text());
        Ok(BookDetails {
            key: key.into(),
            title: doc.select_first("h1")?.ok_or(INVALID)?.text(),
            author,
            status,
            genres: tags.iter().map(|v| v.text()).collect(),
            description: doc.select_first("div.reader-content")?.map(|v| v.text()),
            cover_url: doc
                .select_first("main img[src^='/img/']")?
                .and_then(|v| SITE.image(&v.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, ch) = index(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let data =
            stream(&format!("series/{key}/{ch}/"))?.select(|v| v["pages"][0]["url"].is_string())?;
        data["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| SITE.image(v["url"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
