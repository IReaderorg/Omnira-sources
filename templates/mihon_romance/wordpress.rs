//! Apache-2.0. Keiyoushi src/fr/mangaplexe and src/pt/{taosect,animexnovel}.
//! Published posts, galleries and chapter lists only. No view count mutations.
use crate::{MODULE, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    fold_latin,
    clean,
    select,
    at,
    times,
    gallery,
    option_fields,
    parameter,
    string,
    scalar,
    list,
);

use std::collections::BTreeSet;
const WP: &str = "wp-json/wp/v2";
pub fn filters() -> Vec<FilterDef> {
    match MODULE {
        "mangaplexe" => option_fields(&[("series", "Série"), ("themes", "Thèmes")]),
        "animexnovel" => option_fields(&[("letra", "Ordem"), ("terms", "Categorias")]),
        _ => vec![],
    }
}
pub fn validate(path: &str) -> ResultOf<()> {
    match MODULE {
        "taosect" => clean(path).map(|_| ()),
        "mangaplexe" => {
            if local_path(&format!("/{path}"))? != path {
                return Err(DENIED.into());
            }
            let parts = path.trim_end_matches('/').split('/').collect::<Vec<_>>();
            match parts.as_slice() {
                ["category", "parodies-hentai", _, _] | ["category", "porno-hentai", _] => Ok(()),
                _ => Err(DENIED.into()),
            }
        }
        _ => {
            if local_path(&format!("{SITE}/{path}"))? == path {
                Ok(())
            } else {
                Err(DENIED.into())
            }
        }
    }
}
fn archive(themes: bool, q: &str, series: &str) -> ResultOf<Vec<BookItem>> {
    let name = if themes {
        "porno-hentai"
    } else {
        "heroines-hentai"
    };
    let doc = page(&format!("{SITE}/{name}/"))?;
    let mut books = vec![];
    for figure in doc.select("figure.wp-caption:has(a[href*='/category/'])")? {
        let path = local_path(&need(&figure, "a@href")?)?;
        validate(&path)?;
        if !series.is_empty() && path.split('/').nth(2) != Some(series) {
            continue;
        }
        let caption = need(&figure, "figcaption")?;
        if !caption.to_lowercase().contains(&q.to_lowercase()) {
            continue;
        }
        let title = field(&figure, "figcaption b")?.unwrap_or(caption);
        let cover = select(&figure, "img@src")?.map(|v| {
            if let Some((base, rest)) = v.rsplit_once('-')
                && let Some((size, ext)) = rest.split_once('.')
                && let Some((width, height)) = size.split_once('x')
                && width.parse::<usize>().is_ok()
                && height.parse::<usize>().is_ok()
            {
                return format!("{base}.{ext}");
            }
            v
        });
        books.push(book(&path, &title, cover.as_deref())?);
    }
    Ok(books)
}
fn project_slug(item: &Value) -> ResultOf<String> {
    let path = local_path(required(&item["link"])?)?;
    Ok(clean(
        path.split_once("projeto/")
            .ok_or(BAD)?
            .1
            .trim_end_matches('/'),
    )?
    .to_owned())
}
fn tao(mode: &str, q: &str, n: u32) -> ResultOf<BookPage> {
    let (data, more) = if mode == "latest" {
        let (list, total) = wordpress_posts(&format!(
            "{SITE}/{WP}/capitulos?order=desc&orderby=date&page={n}&per_page=100&_fields=post_id"
        ))?;
        let mut seen = BTreeSet::new();
        let mut ids = vec![];
        for row in array(&list)? {
            let Some(id) = string(&row["post_id"]) else {
                continue;
            };
            if seen.insert(id.clone()) {
                ids.push(decimal(&id)?.to_owned());
            }
        }
        if ids.is_empty() {
            return Ok(BookPage {
                books: vec![],
                has_next_page: n < total,
            });
        }
        (
            xhr_json(&format!(
                "{SITE}/{WP}/projetos?include={}&per_page={}&orderby=include&_fields=title,thumbnail,link",
                ids.join(","),
                ids.len()
            ))?,
            n < total,
        )
    } else {
        let mut url =
            format!("{SITE}/{WP}/projetos?page={n}&per_page=18&_fields=title,thumbnail,link");
        if mode == "popular" {
            url.push_str("&order=desc&orderby=views");
        }
        if !q.is_empty() {
            parameter(&mut url, "search", q);
        }
        let (data, total) = wordpress_posts(&url)?;
        (data, n < total)
    };
    let mut books = vec![];
    for row in array(&data)? {
        let title = Node::parse(required(&row["title"]["rendered"])?)?.text();
        books.push(book(
            &project_slug(row)?,
            &title,
            row["thumbnail"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}
fn related_category(input: &str) -> ResultOf<Vec<BookItem>> {
    let local = public_link(input, &["mangaplexe.com"])?;
    let mut parts = local
        .split('?')
        .next()
        .ok_or(BAD)?
        .trim_matches('/')
        .split('/')
        .collect::<Vec<_>>();
    if parts.first() == Some(&"category") {
        parts.remove(0);
    }
    if parts.len() > 2 && parts[parts.len() - 2] == "page" {
        decimal(parts.last().ok_or(BAD)?)?;
        parts.truncate(parts.len() - 2);
    }
    let (themes, target) = match parts.as_slice() {
        ["heroines-hentai" | "parodies-hentai"] => return archive(false, "", ""),
        ["porno-hentai"] => return archive(true, "", ""),
        ["parodies-hentai", series] => return archive(false, "", series),
        ["parodies-hentai", _, _, ..] => (false, parts[..3].join("/")),
        ["porno-hentai", _, ..] => (true, parts[..2].join("/")),
        _ => return Err(DENIED.into()),
    };
    let url = format!("{SITE}/category/{target}");
    Ok(archive(themes, "", "")?
        .into_iter()
        .filter(|row| row.key.trim_end_matches('/') == url)
        .collect())
}

fn axn_options(mode: &str, f: &[FilterValue]) -> ResultOf<Vec<(String, String)>> {
    if mode == "popular" {
        return Ok(["Mangá", "Manhwa", "Manhua"]
            .into_iter()
            .map(|v| ("terms[]".into(), v.into()))
            .collect());
    }
    let mut fields = Vec::new();
    let letter = filter_text(f, "letra");
    let tags = filter_text(f, "terms");
    if letter.is_empty() && tags.is_empty() {
        return Ok(fields);
    }
    let form = page(&format!("{SITE}/pesquisar"))?;
    for (name, requested, selector) in [
        ("letra", letter, "#grp-alfabeto .axn-chip"),
        (
            "terms[]",
            tags,
            "#grp-demografia .axn-chip, #grp-classificacao .axn-chip, #grp-categorias .axn-chip, #grp-tags .axn-chip",
        ),
    ] {
        if requested.is_empty() {
            continue;
        }
        let choices = form.select(selector)?;
        for value in requested
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let chip = choices
                .iter()
                .find(|node| {
                    node.text().trim() == value || node.attr("data-value").as_deref() == Some(value)
                })
                .ok_or(BAD)?;
            if let Some(value) = chip.attr("data-value").filter(|s| !s.trim().is_empty()) {
                fields.push((name.to_string(), value));
            }
            if name == "letra" {
                break;
            }
        }
    }
    Ok(fields)
}

fn axn_cards(q: &str, n: u32, fields: &[(String, String)]) -> ResultOf<Vec<Node>> {
    let mut body = String::from("?action=axn_filter_obras&posts_per_page=21");
    parameter(&mut body, "search", q);
    parameter(&mut body, "paged", &n.to_string());
    for (key, value) in fields {
        parameter(&mut body, key, value);
    }
    let response = form_document(
        &format!("{SITE}/wp-admin/admin-ajax.php"),
        body.trim_start_matches('?'),
    )?;
    public(response)?.select("a.axn-card")
}

fn axn_chapters(path: &str) -> ResultOf<ChapterPage> {
    let category = need(
        &page(&format!("{SITE}/{path}"))?,
        "[data-categoria]@data-categoria",
    )?;
    let url = format!("{SITE}/wp-json/axn/v1/chapters/{}", clean(&category)?);
    let mut chapters = vec![];
    let mut seen = BTreeSet::new();
    for n in 1..=8 {
        let response = xhr_json(&format!("{url}?page={n}"))?;
        let mut matched = false;
        let count = chapters.len();
        for row in array(&response)? {
            let title = required(&row["title"])?;
            let name = title.split_once('–').map(|t| t.1).unwrap_or(title).trim();
            if !fold_latin(name).contains("capitulo") {
                continue;
            }
            matched = true;
            let key = local_path(required(&row["link"])?)?;
            if !seen.insert(key.clone()) {
                continue;
            }
            chapters.push(chapter(path, &key, name, None)?);
            if chapters.len() > 4096 {
                return Err(LIMIT.into());
            }
        }
        if !matched {
            return Ok(ChapterPage {
                chapters,
                has_next_page: false,
            });
        }
        if chapters.len() == count {
            return Err(BAD.into());
        }
    }
    Err(LIMIT.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "search" && q.starts_with("https://") {
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        if MODULE == "mangaplexe" {
            return Ok(BookPage {
                books: related_category(q)?,
                has_next_page: false,
            });
        }
        let aliases: &[&str] = if MODULE == "animexnovel" {
            &["animexnovel.com"]
        } else {
            &[]
        };
        let tail = public_link(q, aliases)?.split('?').next().ok_or(DENIED)?;
        let parts = tail.trim_matches('/').split('/').collect::<Vec<_>>();
        let path = match (MODULE, parts.as_slice()) {
            ("taosect", ["projeto", slug, ..]) => clean(slug)?,
            ("animexnovel", [_, _]) => tail,
            _ => return Err(DENIED.into()),
        };
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    if MODULE == "taosect" {
        return tao(mode, q, n);
    }
    if MODULE == "mangaplexe" {
        let books = archive(filter_text(f, "themes") == "1", q, filter_text(f, "series"))?;
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let latest = mode == "latest";
    let mut more = false;
    let cards = if latest {
        let mut cards = vec![];
        let doc = page(SITE)?;
        let headings = doc.select("div:has(+ .axn-piz-container)")?;
        for (heading, container) in headings
            .into_iter()
            .zip(doc.select("div + .axn-piz-container")?)
        {
            if heading.text().contains("Últimos Mangás") {
                cards.extend(container.select(".axn-piz-card")?);
            }
        }
        cards
    } else {
        let fields = axn_options(mode, f)?;
        let mut cards = axn_cards(q, n, &fields)?;
        more = cards.len() > 1;
        if more {
            cards.pop();
        }
        // WASM calls do not share mutable listing state. Recover only the
        // prior held card, using exactly the current search parameters.
        if n > 1 {
            let mut prior = axn_cards(q, n - 1, &fields)?;
            if prior.len() > 1
                && let Some(held) = prior.pop()
            {
                cards.insert(0, held);
            }
        }
        cards
    };
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for card in cards {
        let Some(link) = card.attr("href").or(select(&card, "a@href")?) else {
            continue;
        };
        let title = need(&card, "h2, h3, .search-content")?;
        let path = local_path(&link)?;
        if seen.insert(path.clone()) {
            books.push(book(&path, &title, select(&card, "img@src")?.as_deref())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}
fn category(path: &str) -> ResultOf<Value> {
    let slug = path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
    let mut data = xhr_json(&format!("{SITE}/{WP}/categories?slug={slug}&_embed=up"))?;
    if data[0]["id"].is_null() {
        return Err(BAD.into());
    }
    Ok(data[0].take())
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    if MODULE == "mangaplexe" {
        let category = category(path)?;
        let card = archive(path.contains("/porno-hentai/"), "", "")?
            .into_iter()
            .find(|e| e.key == key)
            .ok_or(BAD)?;
        let genres = list(&category["_embedded"]["up"], "name")
            .into_iter()
            .map(|s| s.trim_end_matches(" Hentai").to_owned())
            .collect();
        let description = Node::parse(category["description"].as_str().unwrap_or(""))?.text();
        return Ok(BookDetails {
            key,
            title: card.title,
            cover_url: card.cover_url,
            genres,
            author: None,
            status: None,
            description: Some(
                description
                    .split('[')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_owned(),
            ),
        });
    }
    if MODULE == "taosect" {
        let data = xhr_json(&format!(
            "{SITE}/{WP}/projetos?per_page=1&slug={path}&_fields=title,informacoes,content,thumbnail,link"
        ))?;
        let row = &data[0];
        if project_slug(row)? != path {
            return Err(DENIED.into());
        }
        let details = &row["informacoes"];
        let creators = ["roteiro", "arte"]
            .into_iter()
            .filter_map(|k| string(&details[k]))
            .collect::<Vec<_>>()
            .join(", ");
        return Ok(BookDetails {
            key,
            title: Node::parse(required(&row["title"]["rendered"])?)?.text(),
            author: (!creators.is_empty()).then_some(creators),
            cover_url: cover(row["thumbnail"].as_str()),
            genres: list(&details["generos"], "nome"),
            status: string(&details["status_scan"]["nome"]),
            description: Some(
                Node::parse(row["content"]["rendered"].as_str().unwrap_or(""))?.text(),
            ),
        });
    }
    let script = page(&key)?
        .select_first("#axn-data")?
        .ok_or(BAD)?
        .outer_html();
    let raw = script
        .split_once('>')
        .ok_or(BAD)?
        .1
        .rsplit_once("</")
        .ok_or(BAD)?
        .0;
    let data: Value = serde_json::from_str(raw).map_err(|_| BAD)?;
    let cleanup = |raw: String| {
        raw.replace("(Mangá)", "")
            .replace("(Manhwa)", "")
            .replace("(Manhua)", "")
            .trim()
            .to_owned()
    };
    let title = cleanup(
        string(&data["name"])
            .or_else(|| string(&data["name"][0]))
            .ok_or(BAD)?,
    );
    let alt = cleanup(list(&data["alternateName"], "").join(", "));
    let mut description = string(&data["description"]).unwrap_or_default();
    if !alt.is_empty() && alt != title {
        if !description.is_empty() {
            description.push_str("\n\n");
        }
        description.push_str(&format!("Nomes Alternativos: {alt}"));
    }
    let creators = ["author", "illustrator"]
        .into_iter()
        .filter_map(|k| string(&data[k]["name"]))
        .collect::<Vec<_>>()
        .join(", ");
    let status = match data["creativeWorkStatus"]
        .as_str()
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("ongoing") => Some("Ongoing".into()),
        Some("completed" | "published") => Some("Completed".into()),
        _ => None,
    };
    Ok(BookDetails {
        key,
        title,
        author: (!creators.is_empty()).then_some(creators),
        cover_url: None,
        genres: list(&data["genre"], ""),
        status,
        description: (!description.is_empty()).then_some(description),
    })
}
fn posts(path: &str) -> Result<Value, String> {
    let id = scalar(&category(path)?["id"])?;
    xhr_json(&format!(
        "{SITE}/{WP}/posts?categories={}&order=asc&per_page=100&_fields=date_gmt,featured_media",
        decimal(&id)?
    ))
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n > 1 {
        return Err("source.removed".into());
    }
    match MODULE {
        "taosect" => {
            let data = xhr_json(&format!(
                "{SITE}/{WP}/capitulos?projeto={path}&per_page=1000&order=desc&orderby=sequencia&_fields=nome_capitulo,post_id,slug,data_insercao"
            ))?;
            for row in array(&data)?.iter().rev() {
                chapters.push(chapter(
                    path,
                    clean(required(&row["slug"])?)?,
                    required(&row["nome_capitulo"])?,
                    None,
                )?);
                dates.push(string(&row["data_insercao"]).unwrap_or_default());
            }
        }
        "mangaplexe" => {
            let data = posts(path)?;
            let last = array(&data)?.last().ok_or(BAD)?;
            dates.push(scalar(&last["date_gmt"])?);
            chapters.push(chapter(path, path, "Images", None)?);
        }
        _ => return axn_chapters(path),
    }
    times(&mut chapters, &dates, None)?;
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    match MODULE {
        "taosect" => {
            let data = xhr_json(&format!(
                "{SITE}/{WP}/capitulos/{path}/{}?_fields=id_capitulo,paginas,post_id",
                clean(id)?
            ))?;
            direct(
                array(&data["paginas"])?
                    .iter()
                    .map(|v| image(SITE, required(v)?))
                    .collect::<ResultOf<Vec<_>>>()?,
            )
        }
        "mangaplexe" => {
            let data = posts(path)?;
            let ids = array(&data)?
                .iter()
                .map(|v| {
                    v["featured_media"]
                        .as_u64()
                        .filter(|id| *id > 0)
                        .map(|id| id.to_string())
                        .ok_or(BAD)
                })
                .collect::<Result<Vec<_>, _>>()?;
            if ids.is_empty() || ids.len() > 100 {
                return Err(BAD.into());
            }
            let media = xhr_json(&format!(
                "{SITE}/{WP}/media?include={}&orderby=include&per_page=100&_fields=source_url",
                ids.join(",")
            ))?;
            if array(&media)?.len() != ids.len() {
                return Err(BAD.into());
            }
            direct(
                array(&media)?
                    .iter()
                    .map(|v| image(SITE, required(&v["source_url"])?))
                    .collect::<ResultOf<Vec<_>>>()?,
            )
        }
        _ => {
            let url = format!("{SITE}/{id}");
            let block=page(&url)?.select_first(".spice-block-img-gallery, .wp-block-gallery, .spnc-entry-content, .leitor-cascata")?.ok_or(BAD)?;
            gallery(&block, &url, "img", "src")
        }
    }
}
