//! NineHentai anonymous API lookups. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, templates::catalog::Select};
use serde_json::{Value, json};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.ninehentai",
    name: "NineHentai",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://9hentai.so"],
    description: "NineHentai book search, typed tags and public page lists.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Newest", "0"),
        ("Popular Right now", "1"),
        ("Most Fapped", "2"),
        ("Most Viewed", "3"),
        ("By Title", "4"),
    ],
};
const TAGS: &[(&str, &str, u8)] = &[
    ("include", "Included tags", 1),
    ("exclude", "Excluded tags", 1),
    ("group", "Group", 2),
    ("parody", "Parody", 3),
    ("artist", "Artist", 4),
    ("character", "Character", 5),
    ("category", "Category", 6),
];
fn api(path: &str, body: Value) -> ResultOf<Value> {
    serde_json::from_str(&json_lookup(&SITE, path, &body.to_string())?).map_err(|_| INVALID.into())
}
fn lookup(key: &str) -> ResultOf<Value> {
    let id = key.parse::<u32>().map_err(|_| DENIED)?;
    let mut v = api("/api/getBookByID", json!({"id":id}))?;
    if v["results"]["id"] != id {
        return Err(DENIED.into());
    }
    Ok(v["results"].take())
}
fn item(v: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: v["id"].as_u64().ok_or(INVALID)?.to_string(),
        title: v["title"].as_str().ok_or(INVALID)?.into(),
        cover_url: v["image_server"]
            .as_str()
            .and_then(|s| SITE.image(&format!("{s}1.jpg")).ok()),
        author: None,
    })
}
fn detail(key: &str) -> ResultOf<(Node, Option<i64>)> {
    let id = key.parse::<u32>().map_err(|_| DENIED)?;
    let r = response(&format!("{}/g/{id}", SITE.base()))?;
    Ok((Node::parse(&r.body)?, time::origin_date(&r).ok()))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut fields = vec![
            SORT.definition(),
            FilterDef::Text {
                id: "min".into(),
                label: "Minimum pages".into(),
            },
            FilterDef::Text {
                id: "max".into(),
                label: "Maximum pages".into(),
            },
        ];
        fields.extend(TAGS.iter().map(|&(id, label, _)| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        }));
        fields
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if let Some(key) = q
            .strip_prefix("id:")
            .or_else(|| q.strip_prefix("https://9hentai.so/g/"))
        {
            return Ok(BookPage {
                books: vec![item(&lookup(key.trim().trim_end_matches('/'))?)?],
                has_next_page: false,
            });
        }
        let sort = match list {
            "popular" => 1,
            "latest" => 0,
            _ => SORT
                .selected(f)?
                .unwrap_or("0")
                .parse::<u8>()
                .map_err(|_| INVALID)?,
        };
        let mut include = vec![];
        let mut exclude = vec![];
        let mut queries = 0;
        for &(id, _, kind) in TAGS {
            let Some(field) = f.iter().find(|v| v.id == id) else {
                continue;
            };
            for name in field
                .value
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                queries += 1;
                if queries > 6 {
                    return Err(LIMIT.into());
                }
                let tag = api("/api/getTag", json!({"tag_name":name,"tag_type":kind}))?;
                let Some(row) = tag["results"].get(0) else {
                    continue;
                };
                let value = json!({"id":row["id"].as_u64().ok_or(INVALID)?,"name":row["name"].as_str().ok_or(INVALID)?,
                    "type":row["type"].as_u64().unwrap_or(1)});
                if id == "exclude" {
                    exclude.push(value);
                } else {
                    include.push(value);
                }
            }
        }
        let limit = |id: &str| {
            f.iter()
                .find(|v| v.id == id)
                .and_then(|v| v.value.parse::<u32>().ok())
        };
        let range = [limit("min").unwrap_or(0), limit("max").unwrap_or(2000)];
        let offset = page.checked_sub(1).ok_or(INVALID)?;
        let result = api(
            "/api/getBook",
            json!({"search":{"text":q,"page":offset,"sort":sort,"pages":{"range":range},
            "tag":{"items":{"included":include,"excluded":exclude}}}}),
        )?;
        let books = result["results"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(item)
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            books,
            has_next_page: result["total_count"].as_u64().ok_or(INVALID)? > u64::from(page),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (doc, _) = detail(key)?;
        let d = doc.select_first("div#bigcontainer")?.ok_or(INVALID)?;
        let mut authors = vec![];
        let mut genres = vec![];
        let mut lines = vec![];
        if let Some(t) = d.select_first("h2")? {
            lines.push(t.text());
        }
        for row in d.select("div.field-name")? {
            let field = row.text();
            let Some((label, _)) = field.split_once(':') else {
                continue;
            };
            let names = row
                .select("a.tag")?
                .iter()
                .map(|n| n.text())
                .collect::<Vec<_>>();
            match label.trim() {
                "Group" => authors.extend(names),
                "Tag" => genres.extend(names),
                "Language" | "Artist" | "Parody" | "Category" => {
                    lines.push(format!("{label}: {}", names.join(", ")))
                }
                _ => {}
            }
        }
        let cover_url = doc
            .select_first("meta[property='og:image']")?
            .and_then(|n| n.attr("content"))
            .and_then(|v| SITE.image(&v.replace("/cover.jpg", "/1.jpg")).ok());
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first("h1")?.ok_or(INVALID)?.text(),
            cover_url,
            genres,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            description: (!lines.is_empty()).then(|| lines.join("\n")),
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (d, now) = detail(key)?;
        let date_upload = d
            .select_first("div#info div time")?
            .and_then(|n| time::age(now?, &n.text()));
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
        let v = lookup(key)?;
        let base = v["image_server"].as_str().ok_or(INVALID)?;
        let total = v["total_page"].as_u64().ok_or(INVALID)?;
        if total > 512 {
            return Err(LIMIT.into());
        }
        if !base.ends_with('/') || base.contains('?') {
            return Err(DENIED.into());
        }
        (1..=total)
            .map(|i| SITE.image(&format!("{base}{i}.jpg")))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
