//! Apache-2.0. Keiyoushi extensions-source@79b9d048914d src/pt/blackoutcomics.
//! Public, anonymous pages only. Never supply consent, cookies or login state.
use mihon_madara::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[("Todos", ""), ("Completos", "completed")],
};
struct Blackout;

impl Profile for Blackout {
    const VERSION: u32 = 1;
    type Family = Self;
    const SITE: Site = Site {
        id: "org.omnira.pt.blackoutcomics",
        name: "Blackout Comics",
        language: "pt-BR",
        origin: "https://blackoutcomics.com",
        base: "https://blackoutcomics.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self {
        Self
    }
}

fn public_page(s: &Site, key: &str) -> ResultOf<Node> {
    let doc = s.get(key)?;
    if doc
        .select_first(
            "#age-gate, .age-gate, .age-verification, [data-age-gate], .paywall, .login-wall",
        )?
        .is_some()
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}
fn work_path<'a>(s: &Site, key: &'a str) -> ResultOf<&'a str> {
    let path = s.path(key)?;
    slug(path.strip_prefix("comics/").ok_or(DENIED)?).map_err(|_| DENIED)?;
    Ok(path)
}

fn chapter_path<'a>(s: &Site, key: &'a str) -> ResultOf<&'a str> {
    let (parent, chapter) = key.rsplit_once("/ler/").ok_or(DENIED)?;
    slug(chapter.trim_end_matches('/')).map_err(|_| DENIED)?;
    work_path(s, parent)
}

fn covers(s: &Site, url: Option<&str>) -> Option<String> {
    s.catalog_cover(absolute(&format!("{}/", s.base), url?).ok()?)
}

fn search(s: &Site, query: &str) -> ResultOf<BookPage> {
    let home = public_page(s, &format!("{}/", s.base))?;
    let csrf = attr(&home, "meta[name='csrf-token']", "content")?.ok_or(INVALID)?;
    if csrf.len() > 512 || csrf.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(INVALID.into());
    }
    let mut req = HostHttpRequest::post(
        format!("{}/comics/search-preview", s.base),
        json!({"src":query}).to_string(),
    );
    req.headers
        .insert("Content-Type".into(), "application/json".into());
    req.headers.insert("X-CSRF-Token".into(), csrf);
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    let response = s.request(req)?;
    let data: Value = serde_json::from_str(&response.body).map_err(|_| INVALID)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for item in data["items"].as_array().ok_or(INVALID)? {
        let id = item["PJT_ID"].as_u64().ok_or(INVALID)?;
        if !seen.insert(id) {
            continue;
        }
        let title = item["PJT_NAME"]
            .as_str()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or(INVALID)?;
        let image = item["PJT_IMG_PR_URL"]
            .as_str()
            .filter(|v| !v.is_empty())
            .or(item["PJT_IMG_PR"].as_str());
        books.push(BookItem {
            key: s.url(&format!("comics/{id}"), false)?,
            title: title.into(),
            author: None,
            cover_url: covers(s, image),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn chapter_name(raw: &str) -> ResultOf<String> {
    let number = raw.trim();
    if number.is_empty()
        || number.len() > 24
        || !number
            .split('.')
            .all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(INVALID.into());
    }
    Ok(format!("capitulo-{number}"))
}

// A reader script assigns a JSON array to S. Only consume a complete literal,
// never run scripts or mistake a suffix of another variable (e.g. ADS) for S.
fn page_array(script: &str) -> ResultOf<Option<Vec<String>>> {
    let mut rest = script;
    while !rest.is_empty() {
        let line = rest.trim_start();
        rest = rest.split_once([';', '\n']).map_or("", |(_, tail)| tail);
        let line = ["const ", "let ", "var "]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))
            .unwrap_or(line);
        let Some(value) = line
            .trim_start()
            .strip_prefix('S')
            .and_then(|s| s.trim_start().strip_prefix('='))
        else {
            continue;
        };
        let raw = value.trim_start();
        if !raw.starts_with('[') {
            continue;
        }
        let mut values = serde_json::Deserializer::from_str(raw).into_iter::<Vec<String>>();
        let pages = values.next().ok_or(INVALID)?.map_err(|_| INVALID)?;
        let tail = raw[values.byte_offset()..].trim_start();
        if !tail.is_empty() && !tail.starts_with(';') {
            return Err(INVALID.into());
        }
        if pages.is_empty() || pages.len() > 1024 {
            return Err(INVALID.into());
        }
        return Ok(Some(pages));
    }
    Ok(None)
}

impl Reader for Blackout {
    fn direct_directory(&self) -> Option<&'static str> {
        Some("comics")
    }
    fn trailing_slash(&self) -> bool {
        false
    }
    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        vec![STATUS.definition(), input("gen", "Gênero")]
    }

    fn browse(
        &self,
        s: &Site,
        listing: &str,
        page: u32,
        q: &str,
        f: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if listing != "latest" && page > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        if !q.is_empty() {
            return search(s, q);
        }
        let (url, selector) = match listing {
            "popular" => (
                format!("{}/ranking", s.base),
                "#rankingContent a[href*='/comics/']",
            ),
            "latest" => (
                format!("{}/atualizados-recente?page={page}", s.base),
                ".webtoon-grid a.webtoon-card",
            ),
            _ => {
                let mut form = Form::default();
                if let Some("completed") = STATUS.selected(f)? {
                    form.add("status", "completed");
                }
                if !field(f, "gen").is_empty() {
                    form.add("gen", field(f, "gen"));
                }
                (
                    form.url(&format!("{}/comics", s.base)),
                    ".webtoon-grid a.webtoon-card",
                )
            }
        };
        let doc = public_page(s, &url)?;
        let mut books = vec![];
        let mut seen = BTreeSet::new();
        for card in doc.select(selector)? {
            let href = absolute(&url, &card.attr("href").ok_or(INVALID)?)?;
            let key = s.url(work_path(s, &href)?, false)?;
            if !seen.insert(key.clone()) {
                continue;
            }
            books.push(BookItem {
                key,
                title: text(&card, "h2, .card-title")?.ok_or(INVALID)?,
                author: None,
                cover_url: covers(s, attr(&card, "img", "src")?.as_deref()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: listing == "latest"
                && doc.select_first(".pagerx__link[rel=next]")?.is_some(),
        })
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        work_path(s, key)?;
        let doc = public_page(s, key)?;
        let people = values(
            &doc,
            ".quick-info-item:has(.fa-pen-nib) strong, .quick-info-item:has(.fa-palette) strong",
        )?;
        let status = text(&doc, ".status-pill")?.and_then(|v| {
            let lower = v.to_lowercase();
            if lower.contains("lançamento") {
                Some("Ongoing".into())
            } else if lower.contains("completo") {
                Some("Completed".into())
            } else {
                None
            }
        });
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, ".project-title")?.ok_or(INVALID)?,
            author: (!people.is_empty()).then(|| people.join(", ")),
            status,
            description: paragraph(&doc, ".project-description")?,
            genres: values(&doc, ".project-genres .genre-tag")?,
            cover_url: covers(s, attr(&doc, ".project-cover", "src")?.as_deref()),
        })
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let parent = work_path(s, key)?;
        let doc = public_page(s, key)?;
        let list = doc.select_first("#tab-capitulos-list")?.ok_or(INVALID)?;
        let mut seen = BTreeSet::new();
        let mut rows = vec![];
        for entry in list.select(".normal_ep")? {
            if entry.attr("class").is_some_and(|c| {
                c.split_whitespace()
                    .any(|v| matches!(v, "premium" | "locked" | "disabled"))
            }) || entry
                .select_first(".fa-lock, .locked, .premium, [aria-disabled=true]")?
                .is_some()
            {
                continue;
            }
            let number = text(&entry, ".num")?.ok_or(INVALID)?;
            let url = match attr(&entry, "a[href]", "href")? {
                Some(link) => absolute(key, &link)?,
                None => s.url(&format!("{parent}/ler/{}", chapter_name(&number)?), false)?,
            };
            if chapter_path(s, &url)? != parent {
                return Err(DENIED.into());
            }
            let key = s.url(s.path(&url)?, false)?;
            if !seen.insert(key.clone()) {
                continue;
            }
            let mut title = format!("Capítulo {number}");
            if let Some(name) = text(&entry, ".cell-title strong.line-3")? {
                title.push_str(" - ");
                title.push_str(&name);
            }
            rows.push(ChapterItem {
                key,
                title,
                number: number.parse::<f32>().ok().filter(|n| n.is_finite()),
                date_upload: None,
            });
        }
        rows.reverse();
        Ok(rows)
    }

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        chapter_path(s, key)?;
        let doc = public_page(s, key)?;
        for script in doc.select("script:not([src])")? {
            if let Some(pages) = page_array(&script.text())? {
                let base = format!("{}/", s.base);
                return pages.iter().map(|raw| absolute(&base, raw)).collect();
            }
        }
        Err(INVALID.into())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Blackout>);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_page_arrays() {
        assert_eq!(
            page_array("var ADS = [1]; const S = [\n\"/2\", \"/1\"\n];")
                .expect("pages")
                .expect("array"),
            ["/2", "/1"]
        );
        assert!(page_array("ADS = [\"/ad\"];").expect("ad").is_none());
        assert!(page_array("S=[\"/a\"].concat(x)").is_err());
        assert!(page_array("S=[]").is_err());
    }
    #[test]
    fn numeric_fallback_and_exact_parent() {
        assert_eq!(chapter_name("12.5").as_deref(), Ok("capitulo-12.5"));
        assert!(chapter_name("../9").is_err());
        assert!(chapter_path(&Blackout::SITE, "https://blackoutcomics.com/account/ler/1").is_err());
    }
}
