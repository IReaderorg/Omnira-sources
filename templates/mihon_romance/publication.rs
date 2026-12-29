//! Keiyoushi HentaiIta, HentaiZone, HManga. See guest roots for attribution.
//! Anonymous, mature-only archive reads. Apply site exclusions even to direct keys.
use crate::{CONFIG, MATURE, MODULE, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    clean,
    select,
    at,
    route,
    shown,
    times,
    option_fields,
    parameter,
    string,
    scalar,
);

pub struct Restrictions {
    pub categories: &'static str,
    pub tags: &'static str,
    pub classes: &'static [&'static str],
}

const ZONE: &[(&str, &str)] = &[
    ("Manga hentai", "342"),
    ("Doujinshi", "11"),
    ("Fumetti porno", "363"),
    ("Tutti i fumetti", ""),
];
const ITA: &[(&str, &str)] = &[
    ("Tutti i fumetti", ""),
    ("Manga hentai", "16"),
    ("Fumetti porno", "17"),
    ("Doujinshi", "47"),
    ("3D porn comics", "40"),
    ("Consigliati dal sito", "498"),
];
const SORT: &[(&str, &str)] = &[
    ("Data di uscita", "date"),
    ("Ultimo aggiornamento", "modified"),
    ("Titolo", "title"),
    ("Pertinenza (con testo)", "relevance"),
];
const ORDER: &[(&str, &str)] = &[("Decrescente", "desc"), ("Crescente", "asc")];

fn sections() -> &'static [(&'static str, &'static str)] {
    if MODULE == "hentaizone" { ZONE } else { ITA }
}

fn selected(f: &[FilterValue], id: &str, list: &[(&str, &'static str)]) -> ResultOf<&'static str> {
    let value = filter_text(f, id);
    if value.is_empty() {
        return Ok(list[0].1);
    }
    list.iter()
        .find(|v| v.0 == value)
        .map(|v| v.1)
        .ok_or_else(|| BAD.into())
}

pub fn filters() -> Vec<FilterDef> {
    let mut result = option_fields(&[
        ("categories[terms]", "Categorie / Categorías"),
        ("categories_exclude", "Escludi / Excluir"),
    ]);
    if MODULE != "hmanga" {
        for (id, label, values) in [
            ("section", "Sezione", sections()),
            ("sort", "Ordina per", SORT),
            ("order", "Ordine", ORDER),
        ] {
            result.push(FilterDef::Select {
                id: id.into(),
                label: label.into(),
                options: values.iter().map(|v| v.0.to_owned()).collect(),
            });
        }
    }
    if MODULE == "hentaizone" {
        result.extend(option_fields(&[
            ("tags[terms]", "Tag (ID)"),
            ("tags_exclude", "Escludi tag (ID)"),
        ]));
    }
    result
}

fn linked(input: &str, n: u32) -> ResultOf<BookPage> {
    let aliases: &[&str] = if MODULE == "hmanga" {
        &["www.hmanga.asia"]
    } else {
        &[]
    };
    let raw = public_link(input, aliases)?;
    let parts = raw
        .split('?')
        .next()
        .ok_or(BAD)?
        .trim_end_matches('/')
        .split('/')
        .collect::<Vec<_>>();
    if MODULE == "hmanga"
        && let [kind, slug, ..] = parts.as_slice()
    {
        let taxonomy = match *kind {
            "autor" => "tags",
            "tags" => "categories",
            "series" => "series",
            _ => return Err(DENIED.into()),
        };
        let terms = xhr_json(&format!(
            "{SITE}/wp-json/wp/v2/{taxonomy}?slug={}&_fields=id",
            clean(slug)?
        ))?;
        let Some(term) = array(&terms)?.first() else {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        };
        let id = scalar(&term["id"])?;
        let url = format!(
            "{SITE}/wp-json/wp/v2/posts?page={n}&per_page=24&{taxonomy}={}&_fields=slug,title,_links,_embedded&_embed=wp:featuredmedia",
            decimal(&id)?
        );
        let (rows, pages) = wordpress_posts(&url)?;
        return listing(&rows, n < pages);
    }
    if parts.len() != 1 && MODULE != "hentaiita" {
        return Err(DENIED.into());
    }
    if n != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    Ok(one_book(details(clean(parts.last().ok_or(BAD)?)?)?))
}

fn listing(data: &Value, has_next_page: bool) -> ResultOf<BookPage> {
    let mut seen = std::collections::BTreeSet::new();
    let mut books = vec![];
    for item in array(data)? {
        if !safe(item)? {
            continue;
        }
        let slug = required(&item["slug"])?;
        validate(slug)?;
        if seen.insert(slug) {
            books.push(book(slug, &title(item)?, poster(item))?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn next_archive(doc: &Node, n: u32, count: usize) -> ResultOf<bool> {
    let mut last = None;
    for link in doc.select("a.page-numbers[href]")? {
        let Some(href) = link.attr("href") else {
            continue;
        };
        let page = href
            .split_once("/page/")
            .map(|(_, tail)| tail)
            .or_else(|| {
                href.split(['?', '&'])
                    .find_map(|v| v.strip_prefix("paged="))
            })
            .and_then(|tail| {
                tail.split(|c: char| !c.is_ascii_digit())
                    .next()?
                    .parse::<u32>()
                    .ok()
            })
            .unwrap_or_default();
        last = Some(last.unwrap_or(0u32).max(page));
    }
    Ok(last.map_or(count >= 12, |v| n < v))
}

fn synopsis(post: &Value) -> ResultOf<Option<String>> {
    let Some(html) = post["content"]["rendered"].as_str() else {
        return Ok(None);
    };
    let doc = public(Node::parse(html)?)?;
    let mut raw = doc.text();
    if MODULE == "hentaiita" {
        let mut block = false;
        raw.retain(|c| match c {
            '[' => {
                block = true;
                false
            }
            ']' => {
                block = false;
                false
            }
            _ => !block,
        });
        raw = raw
            .split_whitespace()
            .filter(|v| v.chars().count() < 30)
            .collect::<Vec<_>>()
            .join(" ");
        let lower = raw.to_ascii_lowercase();
        if let Some(end) = [
            "hentai premium",
            "hentai ita premium",
            "nella nostra nuova area premium",
            "volume completo",
            "capitoli successivi",
            "capitoli precedenti",
            "i fumetti e i videogiochi della no safe zone",
        ]
        .into_iter()
        .filter_map(|s| lower.find(s))
        .min()
        {
            raw.truncate(end);
        }
    }
    let text = raw.trim();
    Ok((text.chars().count() >= 20).then(|| text.to_owned()))
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !MATURE {
        return Err(DENIED.into());
    }
    clean(path).map(|_| ())
}

fn safe(row: &Value) -> ResultOf<bool> {
    let title = Node::parse(required(&row["title"]["rendered"])?)?
        .text()
        .to_lowercase();
    let blocked = [
        "loli",
        "shota",
        "shotta",
        "preteen",
        "underage",
        "minorenn",
        "minori",
        "bambin",
        "child",
        "toddler",
        "kodomo",
        "elementari",
    ];
    if title.contains("pre-teen")
        || title
            .split(|c: char| !c.is_alphanumeric())
            .any(|s| blocked.iter().any(|v| s.starts_with(*v)))
    {
        return Ok(false);
    }
    if MODULE == "hmanga" {
        return Ok(true);
    }
    let classes: Vec<_> = match &row["class_list"] {
        Value::Array(v) => v.iter().collect(),
        Value::Object(v) => v.values().collect(),
        _ => return Ok(false),
    };
    Ok(!classes.is_empty()
        && classes.into_iter().all(|v| {
            v.as_str()
                .is_some_and(|c| !CONFIG.classes.contains(&c) && c != "category-premium")
        }))
}

fn fields(detail: bool) -> String {
    let link = if MODULE == "hentaiita" { "link," } else { "" };
    let suffix = if detail {
        "content,_links.wp:featuredmedia,_links.wp:term,_embedded"
    } else {
        "_links.wp:featuredmedia,_embedded"
    };
    format!("id,slug,{link}title,date_gmt,class_list,{suffix}")
}

fn post(slug: &str) -> ResultOf<Value> {
    validate(slug)?;
    let keys = if MODULE == "hmanga" {
        "slug,title,date_gmt,_links,_embedded".into()
    } else {
        fields(true)
    };
    let url = format!(
        "{SITE}/wp-json/wp/v2/posts?slug={slug}&_embed=wp:featuredmedia,wp:term&_fields={keys}"
    );
    let rows = xhr_json(&url)?;
    let item = array(&rows)?.first().ok_or(BAD)?;
    if item["slug"] != slug || !safe(item)? {
        return Err(DENIED.into());
    }
    Ok(item.clone())
}

fn title(item: &Value) -> ResultOf<String> {
    Ok(Node::parse(required(&item["title"]["rendered"])?)?.text())
}
fn poster(item: &Value) -> Option<&str> {
    item["_embedded"]["wp:featuredmedia"][0]["source_url"].as_str()
}

fn gate(url: &mut String, f: &[FilterValue], mode: &str) -> ResultOf<()> {
    let mut include = vec![];
    let mut exclude = vec![];
    if MODULE != "hmanga" {
        let section = selected(f, "section", sections())?;
        if !section.is_empty() {
            include.push(section);
        }
    }
    if MODULE == "hentaiita" && mode == "popular" {
        include.push("498");
    }
    if !CONFIG.categories.is_empty() {
        exclude.push(CONFIG.categories);
    }
    for v in filter_text(f, "categories[terms]")
        .split(',')
        .filter(|v| !v.is_empty())
    {
        include.push(decimal(v.trim())?);
    }
    for v in filter_text(f, "categories_exclude")
        .split(',')
        .filter(|v| !v.is_empty())
    {
        exclude.push(decimal(v.trim())?);
    }
    if !include.is_empty() {
        parameter(url, "categories[terms]", &include.join(","));
        parameter(url, "categories[operator]", "AND");
    }
    if !exclude.is_empty() {
        parameter(url, "categories_exclude", &exclude.join(","));
    }
    if MODULE == "hentaizone" {
        let mut excluded = vec![CONFIG.tags];
        let mut tags = vec![];
        for raw in filter_text(f, "tags_exclude")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            excluded.push(decimal(raw)?);
        }
        for raw in filter_text(f, "tags[terms]")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            tags.push(decimal(raw)?);
        }
        if !tags.is_empty() {
            parameter(url, "tags[terms]", &tags.join(","));
            parameter(url, "tags[operator]", "AND");
        }
        parameter(url, "tags_exclude", &excluded.join(","));
    } else if !CONFIG.tags.is_empty() {
        parameter(url, "tags_exclude", CONFIG.tags);
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if !MATURE {
        return Err(DENIED.into());
    }
    if mode == "search" && q.starts_with("https://") {
        return linked(q, n);
    }
    let mut url = format!("{SITE}/wp-json/wp/v2/posts?page={n}&per_page=24");
    let mut next = None;
    if mode == "popular" && MODULE == "hmanga" {
        url = format!(
            "{SITE}/wp-json/wordpress-popular-posts/v1/popular-posts?range=last7days&limit=24&offset={}&_fields=slug,title,_links,_embedded&_embed=wp:featuredmedia",
            (n - 1) * 24
        );
    } else if mode == "popular" && MODULE == "hentaizone" {
        let mut archive =
            format!("{SITE}/?category_name=hentai-manga&orderby=comment_count&order=desc");
        if n > 1 {
            parameter(&mut archive, "paged", &n.to_string());
        }
        let doc = page(&archive)?;
        let mut ids: Vec<String> = vec![];
        for card in doc.select("article.elementor-post, article.type-post")? {
            let classes = card.attr("class").ok_or(BAD)?;
            if let Some(id) = classes
                .split_whitespace()
                .find_map(|s| s.strip_prefix("post-").and_then(|v| decimal(v).ok()))
                && !ids.iter().any(|v| v == id)
            {
                ids.push(decimal(id)?.to_owned());
            }
        }
        if ids.is_empty() {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        next = Some(next_archive(&doc, n, ids.len())?);
        url = format!(
            "{SITE}/wp-json/wp/v2/posts?include={}&orderby=include&per_page={}&_embed=wp:featuredmedia&_fields={}",
            ids.join(","),
            ids.len(),
            fields(false)
        );
    } else {
        gate(&mut url, f, mode)?;
        if !q.is_empty() {
            parameter(&mut url, "search", q);
        }
        if MODULE == "hmanga" {
            if !q.is_empty() {
                parameter(&mut url, "orderby", "relevance");
            }
            url.push_str("&_fields=slug,title,_links,_embedded&_embed=wp:featuredmedia");
        } else {
            let mut sort = selected(f, "sort", SORT)?;
            if sort == "relevance" && q.is_empty() {
                sort = "date";
            }
            let order = selected(f, "order", ORDER)?;
            url.push_str(&format!(
                "&orderby={sort}&order={order}&_embed=wp:featuredmedia&_fields={}",
                fields(false)
            ));
        }
    }
    if let Some(more) = next {
        return listing(&xhr_json(&url)?, more);
    }
    if MODULE == "hmanga" && mode == "popular" {
        let result = xhr_json(&url)?;
        return listing(&result, array(&result)?.len() == 24);
    }
    let (result, total) = wordpress_posts(&url)?;
    listing(&result, n < total)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let item = post(path)?;
    let mut genres = vec![];
    let mut authors = vec![];
    for group in item["_embedded"]["wp:term"]
        .as_array()
        .into_iter()
        .flatten()
    {
        for term in array(group)? {
            let Some(label) = string(&term["name"]) else {
                continue;
            };
            let label = omnira_source_sdk::host::utilities::entities(&label)?;
            if MODULE == "hmanga" && term["taxonomy"] == "post_tag" {
                if !authors.contains(&label) {
                    authors.push(label);
                }
            } else if (MODULE != "hmanga" || term["taxonomy"] == "category")
                && !genres.contains(&label)
            {
                genres.push(label);
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: title(&item)?,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: synopsis(&item)?,
        cover_url: cover(poster(&item)),
        genres,
        status: Some("Completed".into()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err(BAD.into());
    }
    let item = post(path)?;
    let mut chapters = vec![];
    if MODULE == "hentaizone" {
        let doc = page(&format!("{SITE}/{path}/"))?;
        let links = doc.select("ul.hzc-list a[href]")?;
        let mut seen = std::collections::BTreeSet::new();
        let mut dates = vec![];
        if links.len() >= 2 {
            for link in links {
                if !shown(&link)? {
                    continue;
                }
                let Ok(raw) = href(&link) else {
                    continue;
                };
                let Ok(slug) = clean(raw.trim_matches('/')) else {
                    continue;
                };
                if !seen.insert(slug.to_owned()) {
                    continue;
                }
                let label = link.text();
                let number = label
                    .chars()
                    .skip_while(|c| !c.is_ascii_digit())
                    .take_while(|c| c.is_ascii_digit() || matches!(*c, '.' | ','))
                    .collect::<String>()
                    .replace(',', ".")
                    .parse::<f32>()
                    .ok();
                chapters.push(chapter(path, slug, &label, number)?);
                dates.push(if slug == path {
                    string(&item["date_gmt"]).unwrap_or_default()
                } else {
                    String::new()
                });
            }
            if chapters.is_empty() {
                return Err(DENIED.into());
            }
            times(&mut chapters, &dates, None)?;
        }
    }
    if chapters.is_empty() {
        chapters.push(chapter(
            path,
            path,
            if MODULE == "hmanga" {
                "Capítulo"
            } else {
                "Capitolo unico"
            },
            None,
        )?);
        times(
            &mut chapters,
            &[string(&item["date_gmt"]).unwrap_or_default()],
            None,
        )?;
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let entry = post(id)?;
    if MODULE == "hmanga" {
        let data = xhr_json(&format!(
            "{SITE}/wp-json/wp/v2/posts?slug={id}&_fields=slug,title,content"
        ))?;
        let item = array(&data)?.first().ok_or(BAD)?;
        if item["slug"] != id || !safe(item)? {
            return Err(DENIED.into());
        }
        let doc = public(Node::parse(required(&item["content"]["rendered"])?)?)?;
        for script in doc.select("script")? {
            let text = script.outer_html();
            if let Some((_, tail)) = text.split_once("pages=") {
                let raw = serde_json::Deserializer::from_str(tail)
                    .into_iter::<Vec<String>>()
                    .next()
                    .ok_or(BAD)?
                    .map_err(|_| BAD)?;
                return direct(raw);
            }
        }
        return Err(BAD.into());
    }
    let url = if MODULE == "hentaiita" {
        format!("{SITE}/{}", route(SITE, required(&entry["link"])?)?)
    } else {
        format!("{SITE}/{id}/")
    };
    let doc = page(&url)?;
    if doc
        .select_first("a[href*='patreon.com/checkout']")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    if MODULE == "hentaizone" {
        for node in doc.select("div.gff-gallery[data-images]")? {
            let gallery: Value =
                serde_json::from_str(&need(&node, "@data-images")?).map_err(|_| BAD)?;
            for img in array(&gallery)? {
                urls.push(at(&url, required(&img["src"])?)?);
            }
        }
    } else {
        for script in doc.select("script.sgb-data")? {
            let html = script.outer_html();
            let body = html
                .split_once('>')
                .ok_or(BAD)?
                .1
                .rsplit_once("</script>")
                .ok_or(BAD)?
                .0;
            let gallery: Value = serde_json::from_str(body).map_err(|_| BAD)?;
            for img in array(&gallery["images"])? {
                urls.push(at(&url, required(&img["url"])?)?);
            }
        }
        if urls.is_empty() {
            for img in
                doc.select("#tab-classic img, .wp-block-image img, .blocks-gallery-item img")?
            {
                if let Some(src) = select(&img, "@data-src|data-lazy-src|src")?
                    .filter(|s| s.contains("/wp-content/uploads/"))
                {
                    urls.push(at(&url, &src)?);
                }
            }
        }
    }
    if urls.iter().any(|v| v.contains("/area-premium/")) {
        return Err(DENIED.into());
    }
    let mut seen = std::collections::BTreeSet::new();
    urls.retain(|v| seen.insert(v.clone()));
    direct(urls)
}
