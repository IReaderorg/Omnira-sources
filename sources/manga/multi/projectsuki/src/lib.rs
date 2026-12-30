//! Project Suki book and translation table reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::{html::Node, utilities::html_rows},
    simple::encode_query_component as enc,
    templates::catalog::Select,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.projectsuki",
    name: "Project Suki",
    lang: "multi",
    kind: "manga",
    direction: "rtl",
    nsfw: false,
    latest: true,
    origins: &["https://projectsuki.com"],
    description: "Project Suki book search, translation groups and ordered chapter images.",
};
const MODE: Select<'static> = Select {
    id: "mode",
    label: "Search mode",
    options: &[("Full Site", "site"), ("Simple", "simple")],
};
const ORIGIN: Select<'static> = Select {
    id: "origin",
    label: "Origin",
    options: &[
        ("Any", ""),
        ("Korea", "kr"),
        ("China", "cn"),
        ("Japan", "jp"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Any", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
        ("Cancelled", "cancelled"),
    ],
};
fn id(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.len() > 130 || s.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn post(path: &str, body: Value) -> ResultOf<Value> {
    serde_json::from_str(&ajax_json_lookup(&SITE, path, &body.to_string())?)
        .map_err(|_| INVALID.into())
}
fn simple(q: &str) -> ResultOf<BookPage> {
    let v = post("/api/book/search", json!({"hash":null}))?;
    let lower = q.to_lowercase();
    let words = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<BTreeSet<_>>();
    let mut hits = vec![];
    for (key, row) in v["data"].as_object().ok_or(INVALID)? {
        let title = row["value"].as_str().ok_or(INVALID)?;
        let name = title.to_lowercase();
        let mut score = 0;
        for &word in &words {
            score += name
                .char_indices()
                .filter(|(i, _)| name[*i..].starts_with(word))
                .count();
        }
        if score > 0 {
            hits.push((std::cmp::Reverse(score), title, id(key)?));
        }
    }
    hits.sort();
    let mut books = vec![];
    for (_, title, key) in hits {
        books.push(BookItem {
            key: key.into(),
            title: title.into(),
            author: None,
            cover_url: Some(SITE.image(&format!("/images/gallery/{key}/thumb"))?),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}
fn src(n: &Node) -> Option<String> {
    ["src", "data-src", "data-lazy-src", "srcset"]
        .into_iter()
        .find_map(|k| n.attr(k))
        .and_then(|v| v.split_whitespace().next().map(String::from))
}
fn cover(d: &Node, key: &str) -> ResultOf<Option<String>> {
    for img in d.select("img")? {
        let Some(s) = src(&img) else { continue };
        let Ok(p) = links::path(&SITE, "", &s) else {
            continue;
        };
        if let Some(file) = p.strip_prefix(&format!("images/gallery/{key}/"))
            && !file.contains('/')
            && file.contains("thumb")
        {
            return Ok(Some(SITE.image(&format!("/{p}"))?));
        }
    }
    Ok(None)
}
fn index(doc: &Node, path: &str, latest: bool) -> ResultOf<BookPage> {
    let mut rows: Vec<BookItem> = vec![];
    let mut keys = BTreeMap::new();
    for a in doc.select("a[href]")? {
        let Ok(p) = links::path(&SITE, path, &a.attr("href").ok_or(INVALID)?) else {
            continue;
        };
        let Some(key) = p.strip_prefix("book/") else {
            continue;
        };
        let Ok(key) = id(key) else { continue };
        let i = *keys.entry(key.to_owned()).or_insert_with(|| {
            rows.push(BookItem {
                key: key.to_owned(),
                title: String::new(),
                author: None,
                cover_url: None,
            });
            rows.len() - 1
        });
        if let Some(thumb) = cover(&a, key)? {
            rows[i].cover_url = Some(thumb);
        } else if rows[i].title.is_empty() {
            rows[i].title = a.text();
        }
    }
    rows.retain(|v| !v.title.trim().is_empty());
    Ok(BookPage {
        has_next_page: !latest && rows.len() >= 30,
        books: rows,
    })
}
fn book(key: &str) -> ResultOf<(Node, Option<i64>)> {
    let r = response(&format!("{}/book/{}", SITE.base(), id(key)?))?;
    Ok((Node::parse(&r.body)?, time::origin_date(&r).ok()))
}
fn number(raw: &str) -> Option<(u32, u32)> {
    let s = raw.to_lowercase();
    let value = s
        .split_once("chapter")
        .or_else(|| s.split_once("ch."))
        .or_else(|| s.split_once("ch"))?
        .1
        .trim_start();
    let end = value.bytes().take_while(u8::is_ascii_digit).count();
    let main = value[..end].parse().ok()?;
    let sub = value[end..]
        .trim_start()
        .strip_prefix(['.', ',', '-'])
        .map(str::trim_start)
        .and_then(|v| {
            v[..v.bytes().take_while(u8::is_ascii_digit).count()]
                .parse()
                .ok()
        })
        .unwrap_or(0);
    Some((main, sub))
}
fn below((n, m): (u32, u32)) -> Option<(u32, u32)> {
    match m {
        0 => Some((n.checked_sub(1)?, 0)),
        5 => Some((n, 0)),
        _ => Some((n, m - 1)),
    }
}
fn above((n, m): (u32, u32)) -> Option<(u32, u32)> {
    match m {
        0 | 5 => Some((n.checked_add(1)?, 0)),
        _ => Some((n, m.checked_add(1)?)),
    }
}
struct Row {
    group: String,
    lang: String,
    num: Option<(u32, u32)>,
    chapter: ChapterItem,
}
fn infer(rows: &mut [Row]) {
    for i in 0..rows.len() {
        if rows[i].num.is_some() {
            continue;
        }
        let left = i.checked_sub(1).and_then(|k| rows[k].num).and_then(below);
        let right = rows.get(i + 1).and_then(|r| r.num).and_then(above);
        rows[i].num = match (left, right) {
            (Some(a), Some(b)) if a >= b => Some(b),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            _ => None,
        };
    }
    for i in (1..rows.len()).rev() {
        if rows[i - 1].num.is_none() {
            rows[i - 1].num = rows[i].num.and_then(above);
        }
    }
}
fn table(d: &Node, key: &str, now: Option<i64>) -> ResultOf<Vec<ChapterItem>> {
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    // html_rows keeps the table context while selecting cells. Its field limit
    // bounds the header width. Project only the named columns for data rows.
    let selectors: Vec<_> = (1..=12).map(|i| format!("td:nth-child({i})")).collect();
    let headings: Vec<_> = selectors.iter().map(|s| (s.as_str(), "")).collect();
    for t in d.select("table")? {
        let html = t.outer_html();
        let mut columns = None;
        for row in html_rows(&html, "thead tr", &headings, 128)? {
            let cells = row
                .into_iter()
                .map_while(|cell| cell)
                .map(|s| s.to_lowercase())
                .collect::<Vec<_>>();
            let find = |names: &[&str]| cells.iter().position(|s| names.contains(&s.as_str()));
            if let (Some(ch), Some(group), Some(date)) = (
                find(&["chapter", "chapters"]),
                find(&["group", "groups"]),
                find(&["added", "date"]),
            ) {
                columns = Some((ch, group, date, find(&["language"]), cells.len()));
                break;
            }
        }
        let Some((ch, g, date, l, count)) = columns else {
            continue;
        };
        let mut groups: BTreeMap<String, Vec<Row>> = BTreeMap::new();
        let last = format!("td:nth-child({count}):last-child");
        let link = format!("{} a[href]", selectors[ch]);
        let mut fields = vec![
            (last.as_str(), ""),
            (link.as_str(), "href"),
            (selectors[ch].as_str(), ""),
            (selectors[g].as_str(), ""),
            (selectors[date].as_str(), ""),
        ];
        if let Some(language) = l {
            fields.push((selectors[language].as_str(), ""));
        }
        for row in html_rows(&html, "tbody tr", &fields, 8192)? {
            let [
                Some(_),
                Some(href),
                Some(title),
                Some(group),
                Some(raw),
                extra_columns @ ..,
            ] = row.as_slice()
            else {
                continue;
            };
            let p = links::path(&SITE, &format!("book/{key}"), href)?;
            let Some(rest) = p.strip_prefix(&format!("read/{key}/")) else {
                continue;
            };
            let Some((slug, start)) = rest.split_once('/') else {
                continue;
            };
            if start.is_empty() || start.contains('/') || !seen.insert(id(slug)?.to_string()) {
                continue;
            }
            let group = group.clone();
            let lang = extra_columns
                .first()
                .and_then(Option::as_deref)
                .map(str::to_lowercase)
                .unwrap_or_default();
            let num = number(title);
            let date_upload =
                time::month_day_year(raw).or_else(|| now.and_then(|v| time::age(v, raw)));
            let suffix = [group.as_str(), lang.as_str()]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(" | ");
            let title = if suffix.is_empty() {
                title.clone()
            } else {
                format!("{title} [{suffix}]")
            };
            let chapter = ChapterItem {
                key: chapter_key(key, slug),
                title,
                number: None,
                date_upload,
            };
            groups.entry(group.clone()).or_default().push(Row {
                group,
                lang,
                num,
                chapter,
            });
        }
        for (_, mut rows) in groups {
            infer(&mut rows);
            out.extend(rows);
        }
    }
    out.sort_by(|a, b| (a.num, &a.group, &a.lang).cmp(&(b.num, &b.group, &b.lang)));
    Ok(out
        .into_iter()
        .map(|r| {
            let mut ch = r.chapter;
            ch.number = r.num.and_then(|(n, m)| format!("{n}.{m}").parse().ok());
            ch
        })
        .collect())
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            MODE.definition(),
            ORIGIN.definition(),
            STATUS.definition(),
            FilterDef::Text {
                id: "author".into(),
                label: "Author".into(),
            },
            FilterDef::Text {
                id: "artist".into(),
                label: "Artist".into(),
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let n = page.checked_sub(1).ok_or(INVALID)?;
        if let Some(tail) = q.strip_prefix("https://projectsuki.com/") {
            let (kind, rest) = tail.split_once('/').ok_or(DENIED)?;
            if !matches!(kind, "book" | "read") {
                return Err(DENIED.into());
            }
            let b = self.details(rest.split('/').next().ok_or(DENIED)?)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let path = match list {
            "latest" => String::new(),
            "popular" => format!("browse/{n}"),
            _ if MODE.selected(f)? == Some("simple") => return simple(q),
            _ => {
                let mut p = format!("search?page={n}&q={}", enc(q));
                let mut extra = vec![];
                for (id, val) in [
                    ("origin", ORIGIN.selected(f)?),
                    ("status", STATUS.selected(f)?),
                    (
                        "author",
                        f.iter()
                            .find(|v| v.id == "author")
                            .map(|v| v.value.as_str()),
                    ),
                    (
                        "artist",
                        f.iter()
                            .find(|v| v.id == "artist")
                            .map(|v| v.value.as_str()),
                    ),
                ] {
                    if let Some(s) = val.filter(|s| !s.is_empty()) {
                        extra.push(format!("{id}={}", enc(s)));
                    }
                }
                if !extra.is_empty() {
                    p.push_str(&format!("&adv=1&{}", extra.join("&")));
                }
                p
            }
        };
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        index(&doc, &path, list == "latest")
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (d, _) = book(key)?;
        let title = d
            .select_first("h2[itemprop=title]")?
            .or(d.select_first("h2")?)
            .ok_or(INVALID)?
            .text();
        let mut authors = vec![];
        let mut genres = vec![];
        for a in d.select("a[href]")? {
            let href = a.attr("href").ok_or(INVALID)?;
            if href.contains("author=") {
                authors.push(a.text());
            }
            if href.contains("/genre/") {
                genres.push(a.text());
            }
        }
        let mut desc = d
            .select(".alert, .alert-info")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        if let Some(n) = d
            .select_first("#descriptionCollapse")?
            .or(d.select_first(".description")?)
        {
            desc.push(n.text());
        }
        Ok(BookDetails {
            key: key.into(),
            title,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            genres,
            cover_url: cover(&d, key)?,
            description: (!desc.is_empty()).then(|| desc.join("\n\n")),
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (d, t) = book(key)?;
        table(&d, key, t)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let ch = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let data = post(
            "/callpage",
            json!({"bookid":key,"chapterid":ch,"first":"true"}),
        )?;
        let doc = Node::parse(data["src"].as_str().ok_or(INVALID)?)?;
        let mut pages = BTreeMap::new();
        for n in doc.select("[src],[data-src],[data-lazy-src],[srcset]")? {
            let Some(raw) = src(&n) else { continue };
            let url = links::absolute(&SITE, "", &raw)?;
            let Some(tail) = url.strip_prefix(&format!("{}/images/gallery/{key}/", SITE.base()))
            else {
                continue;
            };
            let Some((uuid, num)) = tail.split_once('/') else {
                continue;
            };
            if uuid.is_empty() {
                return Err(INVALID.into());
            }
            let number = num
                .split('?')
                .next()
                .ok_or(INVALID)?
                .parse::<u32>()
                .map_err(|_| INVALID)?;
            if let Some(prev) = pages.insert(number, url.clone())
                && prev != url
            {
                return Err(INVALID.into());
            }
        }
        Ok(pages.into_values().collect())
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
