//! English comic books from src/en/{keenspot,darthsdroids,thewanderinginn}.
//! Keiyoushi 79b9d048914d, Apache-2.0. Guest notices identify the original sources.
use mihon_illustrated::*;
use omnira_source_sdk::host::{html::Node, utilities::html_rows};
use serde_json::Value;
use std::{collections::BTreeMap, marker::PhantomData};

#[derive(Clone, Copy, PartialEq)]
pub enum Series {
    TwoKinds,
    Droids,
    Inn,
}
use Series::*;

pub trait Config: Default {
    const SERIES: Series;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn title(key: &str, name: &str, author: Option<&str>, cover: Option<String>) -> BookItem {
    BookItem {
        key: key.into(),
        title: name.into(),
        author: author.map(String::from),
        cover_url: cover,
    }
}
fn works<C: Config>() -> ResultOf<Vec<BookItem>> {
    let site = C::site();
    match C::SERIES {
        TwoKinds => Ok(vec![
            title(
                "1",
                "TwoKinds (1 page per chapter)",
                Some("Tom Fischbach"),
                None,
            ),
            title(
                "20",
                "TwoKinds (20 pages per chapter)",
                Some("Tom Fischbach"),
                None,
            ),
        ]),
        Inn => Ok(vec![
            title(
                "table-of-contents",
                "The Wandering Inn",
                Some("pirateaba"),
                Some(
                    site.image("/wp-content/uploads/2024/12/TWIComicPoster2024_wLogo_Websize.png")?,
                ),
            ),
            title(
                "category/mini-comics",
                "The Wandering Inn Mini Comics",
                None,
                Some(site.image("/wp-content/uploads/2025/11/BOCxTWI_thumbs_01_ty421-1.jpg")?),
            ),
        ]),
        Droids => {
            let html = get(&format!("{}/archive.html", site.base()))?;
            let mut name = site.name.to_string();
            let mut books = vec![];
            let cast = [
                "QuiGon", "Anakin2", "ObiWan3", "JarJar2", "Leia4", "Han5", "Luke6", "Cassian",
                "C3PO4", "Finn7", "Han4", "Hux8",
            ];
            let fields = [("th", ""), ("td[colspan='3'] > a", "href")];
            for row in html_rows(&html, DROIDS_ROWS, &fields, 10_000)? {
                let [heading, link] = row.as_slice() else {
                    return Err(INVALID.into());
                };
                if let Some(heading) = heading {
                    name = format!("{} {}", site.name, heading);
                    continue;
                }
                let key = if let Some(href) = link {
                    links::path(site, "archive.html", href)?
                } else {
                    "archive.html".into()
                };
                let character = cast.get(books.len()).copied().unwrap_or("Vader4");
                let cover = site.image(&format!("/cast/{character}.jpg"))?;
                books.push(title(
                    &key,
                    &name,
                    Some("David Morgan-Mar & Co."),
                    Some(cover),
                ));
                if key == "archive.html" {
                    break;
                }
            }
            Ok(books)
        }
    }
}

struct Chapter {
    info: ChapterItem,
    paths: Vec<String>,
}
fn chapter(work: &str, id: &str, title: String, index: usize, paths: Vec<String>) -> Chapter {
    Chapter {
        info: ChapterItem {
            key: chapter_key(work, id),
            title,
            number: Some(index as f32),
            date_upload: None,
        },
        paths,
    }
}
fn kinds(site: &Site, key: &str) -> ResultOf<Vec<Chapter>> {
    let size = match key {
        "1" => 1,
        "20" => 20,
        _ => return Err(DENIED.into()),
    };
    let archive = Node::parse(&get(&format!("{}/archive/", site.base()))?)?;
    let mut pages = vec![];
    for link in archive.select(".chapter-links > a")? {
        let path = links::path(site, "archive/", &link.attr("href").ok_or(INVALID)?)?;
        let id = path
            .strip_prefix("comic/")
            .ok_or(INVALID)?
            .trim_end_matches('/');
        if id.is_empty() || id.contains('/') {
            return Err(INVALID.into());
        }
        let label = link.select_first("span")?.ok_or(INVALID)?.text();
        pages.push((id.to_string(), label));
    }
    let mut parts = vec![];
    for (i, group) in pages.chunks(size).enumerate() {
        let (id, name) = &group[0];
        let label = if size == 1 {
            format!("Page {name}")
        } else {
            format!("Pages {name}-{}", group.last().ok_or(INVALID)?.1)
        };
        let paths = group.iter().map(|(n, _)| format!("comic/{n}/")).collect();
        parts.push(chapter(key, &format!("{key}-{id}"), label, i + 1, paths));
    }
    Ok(parts)
}
const DROIDS_ROWS: &str = "div.text > table.text > tbody > tr";

fn droids(site: &Site, key: &str) -> ResultOf<Vec<Chapter>> {
    let html = get(&format!("{}/{key}", site.base()))?;
    let fields = [
        ("td:nth-child(3) a", "href"),
        ("td:nth-child(3) a", ""),
        ("td[colspan]", "colspan"),
        ("td:first-child a", "href"),
        ("td:first-child a", ""),
    ];
    let mut parts = vec![];
    for row in html_rows(&html, DROIDS_ROWS, &fields, 10_000)? {
        let [third_href, third_title, colspan, first_href, first_title] = row.as_slice() else {
            return Err(INVALID.into());
        };
        let (href, title) = match (third_href, colspan, first_href) {
            (Some(href), _, _) => (href, third_title),
            (None, None, Some(href)) => (href, first_title),
            _ => continue,
        };
        let p = links::path(site, key, href)?;
        let title = title
            .as_deref()
            .ok_or(INVALID)?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        parts.push(chapter(key, &p, title, parts.len(), vec![p.clone()]));
    }
    Ok(parts)
}
fn taxonomy(key: &str) -> ResultOf<(&'static str, u32)> {
    match key {
        "table-of-contents" => Ok(("tags", 1)),
        "category/mini-comics" => Ok(("collection", 37)),
        _ => Err(DENIED.into()),
    }
}
fn all(site: &Site, route: &str) -> ResultOf<Vec<Value>> {
    let mut items = vec![];
    for page in 1..=6 {
        let url = format!(
            "{}/wp-json/wp/v2/{route}&per_page=100&page={page}",
            site.base()
        );
        let res = response(&url)?;
        let total = res
            .headers
            .iter()
            .find(|v| v.0.eq_ignore_ascii_case("x-wp-totalpages"))
            .and_then(|v| v.1.parse::<u32>().ok())
            .ok_or(INVALID)?;
        if total > 6 {
            return Err(LIMIT.into());
        }
        let rows: Vec<Value> = serde_json::from_str(&res.body).map_err(|_| INVALID)?;
        if rows.len() > 100 {
            return Err(LIMIT.into());
        }
        items.extend(rows);
        if page >= total {
            return Ok(items);
        }
    }
    Err(LIMIT.into())
}
fn inn(site: &Site, key: &str) -> ResultOf<Vec<Chapter>> {
    let (tax, category) = taxonomy(key)?;
    let mut names = BTreeMap::new();
    for term in all(site, &format!("{tax}?_fields=id%2Cname%2Cslug"))? {
        let label = Node::parse(term["name"].as_str().ok_or(INVALID)?)?.text();
        let id = term["id"].as_u64().ok_or(INVALID)?;
        let slug = term["slug"].as_str().ok_or(INVALID)?;
        safe_path(slug)?;
        if slug.contains(['/', ':', '?']) {
            return Err(INVALID.into());
        }
        names.insert(label, (id, slug.to_string()));
    }
    let mut groups = BTreeMap::new();
    for post in all(
        site,
        &format!("posts?categories={category}&_fields=date_gmt%2Ctitle%2Cclass_list"),
    )? {
        let label = Node::parse(post["title"]["rendered"].as_str().ok_or(INVALID)?)?.text();
        let name = label.split(':').next().ok_or(INVALID)?.trim();
        let Some((id, slug)) = names.get(name) else {
            continue;
        };
        let date = post["date_gmt"].as_str().ok_or(INVALID)?;
        let entry = groups
            .entry(*id)
            .or_insert_with(|| (date.to_string(), false, name.to_string(), slug.clone()));
        entry.1 |= post["class_list"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .any(|v| v == "post-password-required");
        if date < entry.0.as_str() {
            entry.0 = date.into();
        }
    }
    let mut parts = vec![];
    let mut rows: Vec<_> = groups.into_iter().collect();
    rows.sort_by(|a, b| a.1.0.cmp(&b.1.0));
    for (id, (_, locked, title, slug)) in rows {
        if locked {
            continue;
        }
        let pages = format!(
            "wp-json/wp/v2/posts?{tax}={id}&orderby=date&order=asc&per_page=100&_fields=content"
        );
        parts.push(chapter(key, &slug, title, parts.len() + 1, vec![pages]));
    }
    Ok(parts)
}

fn index<C: Config>(key: &str) -> ResultOf<Vec<Chapter>> {
    match C::SERIES {
        TwoKinds => kinds(C::site(), key),
        Droids => {
            if !works::<C>()?.iter().any(|v| v.key == key) {
                return Err(DENIED.into());
            }
            droids(C::site(), key)
        }
        Inn => inn(C::site(), key),
    }
}
impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if page != 1 {
            return Err(UNSUPPORTED.into());
        }
        let query = q.to_lowercase();
        let books = works::<C>()?
            .into_iter()
            .filter(|v| v.title.to_lowercase().contains(&query))
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let book = works::<C>()?
            .into_iter()
            .find(|v| v.key == key)
            .ok_or(DENIED)?;
        let (description,status,genres)=match C::SERIES {
            Droids=>(Some("A space opera retold as a tabletop campaign.".into()),
                Some(if key=="archive.html" { "Ongoing" } else { "Completed" }.into()),
                vec!["Campaign Comic".into(),"Comedy".into(),"Space Opera".into(),"Science Fiction".into()]),
            Inn if key=="table-of-contents"=>(Some("Erin Solstice becomes an innkeeper in an unfamiliar world. Art by Dana “ArtsyNada” Johns.".into()),Some("Ongoing".into()),vec![]),
            _=>(None,None,vec![]),
        };
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            description,
            status,
            genres,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index::<C>(key)?.into_iter().map(|v| v.info).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let chapter = index::<C>(key)?
            .into_iter()
            .find(|c| c.info.key == part)
            .ok_or(DENIED)?;
        let site = self.site();
        let mut urls = vec![];
        for path in chapter.paths {
            let data = response(&format!("{}/{path}", site.base()))?;
            if C::SERIES == Inn {
                if data
                    .headers
                    .iter()
                    .any(|(k, v)| k.eq_ignore_ascii_case("x-wp-totalpages") && v != "1")
                {
                    return Err(LIMIT.into());
                }
                let rows: Vec<Value> = serde_json::from_str(&data.body).map_err(|_| INVALID)?;
                for row in rows {
                    let doc = Node::parse(row["content"]["rendered"].as_str().ok_or(DENIED)?)?;
                    let images = doc.select("img")?;
                    if images.is_empty() {
                        return Err(DENIED.into());
                    }
                    for img in images {
                        urls.push(links::absolute(site, "", &img.attr("src").ok_or(INVALID)?)?);
                    }
                }
            } else {
                let doc = Node::parse(&data.body)?;
                let images = doc.select(if C::SERIES == TwoKinds {
                    "#content article img"
                } else {
                    "div.center img"
                })?;
                if images.is_empty() {
                    return Err(INVALID.into());
                }
                for img in images {
                    urls.push(links::absolute(
                        site,
                        &path,
                        &img.attr("src").ok_or(INVALID)?,
                    )?);
                    if C::SERIES == TwoKinds {
                        break;
                    }
                }
            }
        }
        Ok(urls)
    }
}
