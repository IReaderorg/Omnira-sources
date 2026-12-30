//! Apache-2.0. Keiyoushi src/fr/mugiwaranostreaming at 79b9d048914d.
//! The illustrated source only. Keep edition, folder and image order separate.
use crate::{SITE, reader::*, shared::*};
use serde_json::json as object;
use std::collections::{BTreeMap, BTreeSet};

inputs!(
    public,
    page,
    public_link,
    clean,
    terms,
    option_fields,
    parameter,
    string,
    scalar,
    list
);
include!("../../../../../templates/mihon_romance/next_frames.rs");

const PAGES: &str = "https://scans.mugiwara-no-streaming.com";
fn parts(path: &str) -> ResultOf<(&str, &str)> {
    let (slug, version) = path.split_once("/scans/").ok_or(BAD)?;
    Ok((clean(slug)?, clean(version)?))
}
pub fn validate(path: &str) -> ResultOf<()> {
    parts(path).map(|_| ())
}
pub fn filters() -> Vec<FilterDef> {
    option_fields(&[
        ("orderBy", "Ordre"),
        ("filteredTypes", "Type"),
        ("filteredCategories", "Genres"),
        ("filteredThemes", "Thèmes"),
    ])
}
fn artwork(slug: &str, name: &str) -> ResultOf<String> {
    if name.contains("..") || name.contains(['?', '#', ':', '\\']) {
        return Err(DENIED.into());
    }
    Ok(format!(
        "https://static.mugiwara-no-streaming.com/w600/Animes/{slug}/{}.webp",
        name.trim_end_matches(".webp")
    )
    .replace(' ', "%20"))
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if q.starts_with("https://") {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let route = public_link(q, &[])?
            .split('?')
            .next()
            .ok_or(DENIED)?
            .trim_end_matches('/')
            .strip_prefix("catalogue/")
            .ok_or(DENIED)?;
        let path = if route.contains('/') {
            validate(route)?;
            route.to_owned()
        } else {
            format!("{}/scans/original", clean(route)?)
        };
        return Ok(one_book(details(&path)?));
    }
    if mode == "latest" {
        let mut seen = BTreeSet::new();
        let data = xhr_json(&format!("{SITE}/api/recently-added"))?;
        for item in array(&data["items"])? {
            if item["type"] != "scan" {
                continue;
            }
            let path = required(&item["redirect"])?
                .strip_prefix("/catalogue/")
                .ok_or(BAD)?
                .trim_end_matches('/');
            if validate(path).is_err() || !seen.insert(path) {
                continue;
            }
            books.push(book(
                path,
                required(&item["animeName"])?,
                item["affiche"].as_str(),
            )?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let (data, key) = if q.trim().is_empty() {
        let order = if mode == "popular" || filter_text(f, "orderBy") == "note" {
            "note"
        } else {
            "alpha"
        };
        let mut body =
            object!({"page":n,"itemsPerPage":50,"filteredAvailability":["Scans"],"orderBy":order});
        for key in ["filteredTypes", "filteredCategories", "filteredThemes"] {
            let values = filter_text(f, key)
                .split(',')
                .map(str::trim)
                .filter(|s| !matches!(*s, "" | "Shotacon" | "Viol"))
                .collect::<Vec<_>>();
            if !values.is_empty() {
                body[key] = object!(values);
            }
        }
        (post_json("api/catalogue-filters", body)?, "animes")
    } else {
        let mut url = format!("{SITE}/api/search");
        parameter(&mut url, "q", q);
        (xhr_json(&url)?, "results")
    };
    let mut versions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for url in terms(&page(&format!("{SITE}/sitemap.xml"))?, "loc")? {
        let Ok(route) = local_path(&url) else {
            continue;
        };
        let Some(path) = route.trim_end_matches('/').strip_prefix("catalogue/") else {
            continue;
        };
        if let Ok((slug, version)) = parts(path) {
            versions
                .entry(slug.into())
                .or_default()
                .push(version.into());
        }
    }
    let mut seen = BTreeSet::new();
    for item in array(&data[key])? {
        let slug = clean(required(&item["slug"])?)?;
        for version in versions.get(slug).into_iter().flatten() {
            let path = format!("{slug}/scans/{version}");
            if !seen.insert(path.clone()) {
                continue;
            }
            let mut name = scalar(&item["anime"])?;
            if version != "original" {
                name.push_str(&format!(": {}", version.replace('-', " ")));
            }
            let art = string(&item["carte"])
                .or_else(|| string(&item["wallpaper"]))
                .map(|v| artwork(slug, &v))
                .transpose()?;
            books.push(book(&path, &name, art.as_deref())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: data["pagination"]["totalPages"]
            .as_u64()
            .is_some_and(|total| total > u64::from(n)),
    })
}
fn edition<'a>(scans: &'a Value, version: &str) -> ResultOf<&'a Value> {
    if let Some(found) = scans["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["slug"] == version)
    {
        return Ok(found);
    }
    if scans.is_object()
        && (scans["slug"] == version || (version == "original" && scans["slug"].is_null()))
    {
        return Ok(scans);
    }
    Err("source.removed".into())
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (slug, version) = parts(path)?;
    let data = payload(
        &page(&format!("{SITE}/catalogue/{slug}"))?,
        &["/options/SCANS_OPTIONS", "/anime", "/synopsis"],
    )?;
    if data["slug"] != slug {
        return Err(DENIED.into());
    }
    let options = &data["options"];
    let scans = edition(&options["SCANS_OPTIONS"], version)?;
    let mut title = scalar(&data["anime"])?;
    if let Some(name) = string(&scans["name"]) {
        title.push_str(&format!(": {name}"));
    }
    let art = string(&scans["image"])
        .or_else(|| string(&options["carte"]))
        .or_else(|| string(&options["saisons"].as_array()?.last()?["image"]))
        .map(|v| artwork(slug, &v))
        .transpose()?;
    let mut genres = list(&data["category"], "");
    genres.extend(list(&data["themes"], ""));
    genres.extend(string(&data["type"]));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: None,
        status: None,
        genres,
        cover_url: cover(art.as_deref()),
        description: string(&data["synopsis"]),
    })
}
struct Plan {
    prefix: String,
    zero: bool,
    special: BTreeMap<i32, String>,
    folders: BTreeMap<i32, (String, u64)>,
    recent: BTreeSet<i32>,
}
impl Plan {
    fn number(&self, i: i32) -> i32 {
        i - i32::from(self.zero) - self.special.range(..i).count() as i32
    }
}
fn remote(name: &str) -> ResultOf<BTreeMap<i32, (String, u64)>> {
    let mut url = format!("{SITE}/api/taille-proxy");
    parameter(&mut url, "slug", name);
    let data = xhr_json(&url)?;
    let mut out = BTreeMap::new();
    for (key, val) in data.as_object().ok_or(BAD)? {
        if let Ok(i) = key.parse::<i32>()
            && (0..=100000).contains(&i)
        {
            out.insert(
                i,
                (format!("{name}/{key}/{{1}}.jpg"), val.as_u64().ok_or(BAD)?),
            );
        }
    }
    Ok(out)
}
fn plan(path: &str) -> ResultOf<Plan> {
    let (slug, version) = parts(path)?;
    let options = payload(
        &page(&format!("{SITE}/catalogue/{path}"))?,
        &["/SCANS_OPTIONS"],
    )?;
    let scans = edition(&options["SCANS_OPTIONS"], version)?;
    let prefix = string(&scans["prefix"]).unwrap_or_else(|| "Chapitre".into());
    let mut special = BTreeMap::new();
    for (pos, item) in scans["CHAPITRE_SPECIAUX"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let label = scalar(item)?;
        let (key, name) = label.split_once(" -- ").unwrap_or((&label, ""));
        let folder = key
            .parse::<i32>()
            .ok()
            .and_then(|v| v.checked_add(1))
            .ok_or(BAD)?;
        special.insert(
            folder,
            if name.is_empty() {
                format!("{prefix} Special {}", pos + 1)
            } else {
                name.into()
            },
        );
    }
    let mut folders = BTreeMap::new();
    if let Some(name) = string(&scans["IMAGE_URL"]) {
        folders = remote(&name)?;
        let singles = remote(&format!("{name} pp"))?;
        if singles.len() > folders.len() / 2 {
            folders.extend(singles);
        }
    } else {
        for (key, template) in scans["pages"].as_object().ok_or(BAD)? {
            let i = key.parse::<i32>().map_err(|_| BAD)?;
            if !(0..=100000).contains(&i) {
                return Err(LIMIT.into());
            }
            folders.insert(
                i,
                (
                    scalar(template)?,
                    scans["tailles"][key].as_u64().ok_or(BAD)?,
                ),
            );
        }
    }
    let mut plan = Plan {
        prefix,
        zero: scans["fromZero"] == true,
        special,
        folders,
        recent: BTreeSet::new(),
    };
    if scans["enDirect"] == true {
        let data = xhr_json(&format!(
            "{SITE}/api/scans-direct?anime={slug}&version={version}"
        ))?;
        let excluded = list(&data["enAnglais"], "");
        let numbers = data["tailles"]
            .as_object()
            .ok_or(BAD)?
            .keys()
            .filter(|s| !excluded.contains(s))
            .filter_map(|v| v.parse::<i32>().ok())
            .collect::<BTreeSet<_>>();
        let last = plan.folders.keys().next_back().copied().ok_or(BAD)?;
        if numbers.len() > 4000 {
            return Err(LIMIT.into());
        }
        for i in last + 1..=last + numbers.len() as i32 {
            if numbers.contains(&plan.number(i)) {
                plan.recent.insert(i);
            }
        }
    }
    Ok(plan)
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let plan = plan(path)?;
    let mut chapters = vec![];
    // Keep exactly the folder table that authorized this selection. Refreshing
    // it again could switch editions or change the numbering of direct scans.
    let mut routes = serde_json::Map::new();
    for &i in plan.folders.keys().chain(plan.recent.iter()) {
        let number = plan.number(i);
        let route = if let Some((template, count)) = plan.folders.get(&i) {
            if *count == 0 {
                continue;
            }
            object!({"template":template,"count":count})
        } else {
            object!({"number":number})
        };
        routes.insert(i.to_string(), route);
        let name = plan
            .special
            .get(&i)
            .cloned()
            .unwrap_or_else(|| format!("{} {number}", plan.prefix));
        chapters.push(chapter(
            path,
            &i.to_string(),
            &name,
            (!plan.special.contains_key(&i)).then_some(number as f32),
        )?);
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication: Publication {
            current_index: Some(Value::Object(routes)),
            ..Publication::default()
        },
    })
}
fn link(raw: &str) -> ResultOf<String> {
    if raw.contains("..") || raw.contains(['\\', ':', '?', '#']) {
        return Err(DENIED.into());
    }
    Ok(format!("{PAGES}/{}", raw.trim_start_matches('/')).replace(' ', "%20"))
}
pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let route = selection.index()?.get(id).ok_or(DENIED)?;
    if let Some(template) = route["template"].as_str() {
        let count = route["count"].as_u64().ok_or(BAD)?;
        if count > 1024 {
            return Err(LIMIT.into());
        }
        let first = template
            .rsplit_once('{')
            .and_then(|p| p.1.split_once('}'))
            .ok_or(BAD)?
            .0;
        let start = decimal(first)?.parse::<u64>().map_err(|_| BAD)?;
        let width = first.len();
        if width > 15 || template.len() > 1000 {
            return Err(LIMIT.into());
        }
        let key = format!("{{{first}}}");
        let mut urls = vec![];
        for i in start..start + count {
            urls.push(link(&template.replace(&key, &format!("{i:0width$}")))?);
        }
        return direct(urls);
    }
    let (slug, version) = parts(selection)?;
    let number = route["number"].as_i64().ok_or(DENIED)?;
    let data = xhr_json(&format!(
        "{SITE}/api/scans-direct?anime={slug}&version={version}&chapitre={number}"
    ))?;
    direct(
        array(&data["pages"])?
            .iter()
            .map(|v| link(required(v)?))
            .collect::<ResultOf<Vec<_>>>()?,
    )
}
