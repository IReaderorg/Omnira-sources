//! Keiyoushi src/all/thelibraryofohara, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::templates::catalog::Select;

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Bahasa Indonesia", "id"),
        ("Español", "es"),
        ("Italiano", "it"),
        ("العربية", "ar"),
        ("Français", "fr"),
    ],
};
const REVERIE: &str = "699200615";

fn categories(lang: &str) -> ResultOf<&'static [&'static str]> {
    match lang {
        "en" => Ok(&[
            "589813936",
            "607613583",
            "43972770",
            "9363667",
            "634609261",
            REVERIE,
            "139757",
            "22695",
            "648324575",
        ]),
        "id" => Ok(&["702404482", REVERIE]),
        "fr" | "ar" | "it" => Ok(&[REVERIE]),
        "es" => Ok(&["693784776", REVERIE]),
        _ => Err(DENIED.into()),
    }
}

fn matches_language(lang: &str, reverie: bool, title: &str) -> bool {
    if !reverie {
        return lang != "es" || !title.contains("Indonesia");
    }
    let languages = [
        ("id", "Indonesia"),
        ("es", "Spanish"),
        ("fr", "French"),
        ("ar", "Arabic"),
        ("it", "Italian"),
    ];
    if lang == "en" {
        return !languages.iter().any(|(_, name)| title.contains(*name));
    }
    languages
        .iter()
        .any(|(code, name)| lang == *code && title.contains(*name))
}

fn category(key: &str) -> ResultOf<(&str, String)> {
    let (lang, path) = key.split_once('/').ok_or(DENIED)?;
    categories(lang)?;
    safe_path(path)?;
    if !path.starts_with("category/") || path.contains([':', '?']) {
        return Err(DENIED.into());
    }
    Ok((lang, format!("{path}/")))
}

fn load(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}

fn headline(doc: &Node) -> ResultOf<String> {
    Ok(doc.select_first("h2.entry-title a")?.ok_or(INVALID)?.text())
}

fn picture(img: &Node, path: &str) -> ResultOf<String> {
    let raw = ["data-orig-file", "data-lazy-src", "data-src", "src"]
        .into_iter()
        .filter_map(|name| img.attr(name))
        .find(|s| !s.trim().is_empty() && !s.trim_start().starts_with("data:"))
        .ok_or(INVALID)?;
    links::absolute(&SITE, path, &raw)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANG.definition()]
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or(SITE.lang)
    }
    fn browse(&self, _: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let lang = LANG.selected(f)?.unwrap_or("en");
            let selector = categories(lang)?
                .iter()
                .map(|id| format!("#categories-7 ul li.cat-item-{id}"))
                .collect::<Vec<_>>()
                .join(", ");
            for item in load("")?.select(&selector)? {
                let a = item.select_first("a")?.ok_or(INVALID)?;
                let title = a.text();
                if !title.to_lowercase().contains(&q.to_lowercase()) {
                    continue;
                }
                let path = links::path(&SITE, "", &a.attr("href").ok_or(INVALID)?)?;
                let key = format!("{lang}/{}", path.trim_end_matches('/'));
                books.push(BookItem {
                    key,
                    title,
                    author: None,
                    cover_url: item
                        .select_first("img")?
                        .and_then(|img| picture(&img, "").ok()),
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, path) = category(key)?;
        let doc = load(&path)?;
        let title = doc
            .select_first("h1.page-title")?
            .ok_or(INVALID)?
            .text()
            .replace("Category: ", "");
        let mut cover_url = None;
        for article in doc.select("article")? {
            if !matches_language(lang, title.contains("Reverie"), &headline(&article)?) {
                continue;
            }
            cover_url = article
                .select_first("img")?
                .and_then(|n| picture(&n, &path).ok());
            if cover_url.is_some() {
                break;
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title,
            cover_url,
            author: None,
            description: None,
            genres: vec![],
            status: Some("Ongoing".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (lang, mut path) = category(key)?;
        let mut chapters = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut reverie = None;
        loop {
            if seen.len() >= 8 || !seen.insert(path.clone()) {
                return Err(LIMIT.into());
            }
            let doc = load(&path)?;
            let articles = doc.select("article")?;
            if articles.is_empty() {
                break;
            }
            // A bonus post may lack the series name. Use the category heading
            // before falling back to the first post on older WordPress layouts.
            if doc
                .select_first("h1.page-title")?
                .is_some_and(|n| n.text().contains("Reverie"))
            {
                reverie = Some(true);
            }
            for article in articles {
                let title = headline(&article)?;
                let is_reverie = *reverie.get_or_insert_with(|| title.contains("Reverie"));
                if !matches_language(lang, is_reverie, &title) {
                    continue;
                }
                let href = article
                    .select_first("a.entry-thumbnail")?
                    .and_then(|n| n.attr("href"))
                    .ok_or(INVALID)?;
                let route = links::path(&SITE, &path, &href)?;
                chapters.push(ChapterItem {
                    key: chapter_key(key, &route),
                    title,
                    date_upload: None,
                    number: None,
                });
            }
            let Some(next) = doc
                .select_first("div.nav-previous a")?
                .and_then(|n| n.attr("href"))
            else {
                break;
            };
            path = links::path(&SITE, &path, &next)?;
        }
        chapters.reverse();
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        pages(part)
    }
    fn listed_pages(
        &self,
        _work: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        // The adapter already checked this exact chapter in the current archive.
        Ok(pages(&row.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

fn pages(part: &str) -> ResultOf<Vec<String>> {
    let path = part.split_once("/chapter/").ok_or(DENIED)?.1;
    load(path)?
        .select("div.entry-content a img, div.entry-content img.size-full")?
        .iter()
        .map(|img| picture(img, path))
        .collect()
}
