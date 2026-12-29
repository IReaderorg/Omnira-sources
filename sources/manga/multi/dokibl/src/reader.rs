//! Keiyoushi src/all/dokibl, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use std::collections::BTreeMap;

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[("English", "en"), ("Bahasa Indonesia", "id")],
};

fn prefix(lang: &str) -> ResultOf<&'static str> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    match lang {
        "en" => Ok("manga-"),
        "id" => Ok("id/komik-"),
        _ => Err(DENIED.into()),
    }
}

fn route(key: &str) -> ResultOf<String> {
    let (lang, slug) = key.split_once('/').ok_or(DENIED)?;
    safe_path(slug)?;
    if slug.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(format!("{}{slug}", prefix(lang)?))
}

fn field<'a>(fields: &'a [FilterValue], id: &str) -> &'a str {
    fields
        .iter()
        .find(|f| f.id == id)
        .map(|v| v.value.trim())
        .unwrap_or("")
}

fn parameters(
    path: &str,
    f: &[FilterValue],
    params: &mut BTreeMap<String, String>,
) -> ResultOf<()> {
    let min = field(f, "min_ch");
    if !min.is_empty() {
        params.insert(
            "min_ch".into(),
            min.parse::<u32>().map_err(|_| INVALID)?.to_string(),
        );
    }
    if ["g", "xg", "options"]
        .iter()
        .all(|k| field(f, k).is_empty())
    {
        return Ok(());
    }
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    let form = doc.select_first("form.filter")?.ok_or(INVALID)?;
    let buttons = form.select("[data-tri=g] button")?;
    for key in ["g", "xg"] {
        let mut values = vec![];
        for term in field(f, key)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let button = buttons
                .iter()
                .find(|n| n.text().trim().eq_ignore_ascii_case(term))
                .ok_or(INVALID)?;
            values.push(button.attr("data-v").ok_or(INVALID)?);
        }
        if !values.is_empty() {
            params.insert(key.into(), values.join(","));
        }
    }
    for term in field(f, "options")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let mut found = false;
        for select in form.select("select[name]")? {
            let key = select.attr("name").ok_or(INVALID)?;
            let Some(option) = select
                .select("option")?
                .into_iter()
                .skip(1)
                .find(|n| n.text().trim().eq_ignore_ascii_case(term))
            else {
                continue;
            };
            if found
                || params
                    .insert(key, option.attr("value").ok_or(INVALID)?)
                    .is_some()
            {
                return Err(INVALID.into());
            }
            found = true;
        }
        if !found {
            return Err(INVALID.into());
        }
    }
    Ok(())
}

fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let path = route(key)?;
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    let mut chapters = vec![];
    for a in doc.select(".ch-list > li > a")? {
        let href = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
        let slug = href.strip_prefix(&format!("{path}/")).ok_or(DENIED)?;
        let title = a.select_first(".ch-name")?.ok_or(INVALID)?.text();
        chapters.push((
            ChapterItem {
                key: chapter_key(key, slug),
                title,
                date_upload: None,
                number: None,
            },
            href,
        ));
    }
    chapters.reverse();
    Ok(chapters)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or(SITE.lang)
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut out = vec![LANG.definition()];
        for (id, label) in [
            ("g", "Include genres"),
            ("xg", "Exclude genres"),
            ("min_ch", "Minimum chapters"),
            ("options", "Site options (comma separated)"),
        ] {
            out.push(FilterDef::Text {
                id: id.into(),
                label: label.into(),
            });
        }
        out
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANG.selected(fields)?.unwrap_or("en");
        let prefix = prefix(lang)?;
        let mut path = if lang == "id" { "id/search" } else { "search" }.to_owned();
        let mut params = BTreeMap::new();
        match listing {
            "popular" => {
                params.insert("sort".into(), "views_day".into());
            }
            "latest" => {
                params.insert("sort".into(), "latest".into());
            }
            "search" => {
                if !q.is_empty() {
                    params.insert("q".into(), q.into());
                }
                parameters(&path, fields, &mut params)?;
            }
            _ => return Err(UNSUPPORTED.into()),
        }
        if page > 1 {
            params.insert("page".into(), page.to_string());
        }
        if !params.is_empty() {
            path.push('?');
            path.push_str(
                &params
                    .iter()
                    .map(|(k, v)| format!("{}={}", enc(k), enc(v).replace("%2C", ",")))
                    .collect::<Vec<_>>()
                    .join("&"),
            );
        }
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        let mut books = vec![];
        for card in doc.select(".wrap > .grid > .card")? {
            let a = card.select_first(".card-title a")?.ok_or(INVALID)?;
            let route = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            let slug = route
                .trim_end_matches('/')
                .strip_prefix(prefix)
                .ok_or(DENIED)?;
            books.push(BookItem {
                key: format!("{lang}/{slug}"),
                title: a.text(),
                author: None,
                cover_url: card
                    .select_first(".card-cover img")?
                    .and_then(|img| links::absolute(&SITE, &path, &img.attr("src")?).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first(".pager a[rel=next]")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let path = route(key)?;
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        let mut author = None;
        let mut status = None;
        for row in doc.select(".meta-tbl tr")? {
            let Some(label) = row.select_first("th")? else {
                continue;
            };
            match label.text().as_str() {
                "Status" => status = row.select_first("td")?.map(|n| n.text()),
                "Writer" | "Penulis" => {
                    let credits = row
                        .select("td .au-item > span:last-child")?
                        .iter()
                        .map(Node::text)
                        .collect::<Vec<_>>();
                    if !credits.is_empty() {
                        author = Some(credits.join(", "));
                    }
                }
                _ => {}
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: doc.select_first(".info-main h1")?.ok_or(INVALID)?.text(),
            author,
            status,
            description: doc.select_first(".desc")?.map(|n| n.text()),
            cover_url: doc
                .select_first(".info-cover img")?
                .and_then(|img| links::absolute(&SITE, &path, &img.attr("src")?).ok()),
            genres: doc
                .select(".info-genres a")?
                .iter()
                .map(Node::text)
                .collect(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, path) = index(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        doc.select(".page-chapter img")?
            .iter()
            .map(|img| links::absolute(&SITE, &path, &img.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
