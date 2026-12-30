//! Apache-2.0. Keiyoushi src/fr/animesama at 79b9d048914d.
//! Read literal scan-panel metadata and counts. Never execute site scripts.
use crate::{SITE, reader::*, shared::*};
use omnira_source_sdk::simple::encode_query_component as encode;

inputs!(
    public,
    page,
    clean,
    select,
    terms,
    at,
    route,
    option_fields,
    parameter
);

const COUNTS: &str = "s2/scans/get_nb_chap_et_img.php";
pub fn filters() -> Vec<FilterDef> {
    option_fields(&[("genre", "Genres")])
}
pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "catalogue/")
}
fn artwork(doc: &Node, selector: &str) -> ResultOf<Option<String>> {
    let Some(node) = doc.select_first(selector)? else {
        return Ok(None);
    };
    Ok(["data-src", "data-lazy-src", "src"]
        .into_iter()
        .filter_map(|attr| node.attr(attr))
        .find_map(|s| cover(Some(&s))))
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if n > 1 && mode == "latest" {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let latest = mode == "latest";
    let mut url = if latest {
        format!("{SITE}/")
    } else {
        SITE.to_string()
    };
    if !latest {
        url.push_str("/catalogue");
        parameter(&mut url, "type[]", "Scans");
        if mode == "search" {
            parameter(&mut url, "search", q);
        }
        parameter(&mut url, "page", &n.to_string());
        for item in filter_text(f, "genre").split(',').filter(|s| !s.is_empty()) {
            parameter(&mut url, "genre[]", item.trim());
        }
    }
    let doc = page(&url)?;
    let mut books = vec![];
    for card in doc.select(if latest {
        "div#containerAjoutsScans > div"
    } else {
        "div#list_catalog > div"
    })? {
        let path = route(&url, &need(&card, "a@href")?)?;
        let key = path.strip_suffix("scan/vf/").unwrap_or(&path);
        validate(key)?;
        books.push(book(
            key,
            &need(&card, ".as-carte-titre")?,
            artwork(&card, "img")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: !latest
            && doc
                .select_first("#list_pagination .pagi-actuelle + a")?
                .is_some(),
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = page(&key)?;
    let mut author = None;
    let mut status = None;
    for (label, value) in doc
        .select("dl.oe-infos dt")?
        .iter()
        .zip(doc.select("dl.oe-infos dd")?)
    {
        if label.text().contains("Auteur") {
            author = Some(value.text());
        }
        if label.text().contains("Statut") {
            status = Some(value.text());
        }
    }
    Ok(BookDetails {
        key,
        title: need(&doc, "h1#titreOeuvre")?,
        author,
        status,
        description: field(&doc, "p#synopsisText")?,
        genres: terms(&doc, ".genre-pill")?,
        cover_url: artwork(&doc, ".oe-affiche img")?.or_else(|| {
            doc.select_first("meta[property='og:image']")
                .ok()
                .flatten()
                .and_then(|m| m.attr("content"))
                .and_then(|s| cover(Some(&s)))
        }),
    })
}
fn panels(doc: &Node) -> ResultOf<Vec<(String, String)>> {
    let mut out = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for script in doc.select("script")? {
        let text = script.text();
        if !text.contains("panneauScan(\"nom\", \"url\")") {
            continue;
        }
        for line in text.split(';').skip(1) {
            let Some((_, args)) = line.split_once("panneauScan(\"") else {
                continue;
            };
            let Some((label, tail)) = args.split_once("\", \"") else {
                continue;
            };
            let Some((path, _)) = tail.split_once("\")") else {
                continue;
            };
            if path.contains("va")
                || path == "url"
                || !seen.insert(path.trim_matches('/').to_owned())
            {
                continue;
            }
            for piece in path.trim_matches('/').split('/') {
                clean(piece)?;
            }
            out.push((
                label
                    .replace("Scans", "")
                    .replace(['(', ')'], "")
                    .trim()
                    .to_owned(),
                path.into(),
            ));
        }
    }
    Ok(out)
}
fn chapter_names(doc: &Node, count: usize) -> ResultOf<Vec<String>> {
    if count > 4000 {
        return Err(LIMIT.into());
    }
    let mut result = vec![];
    let mut delay = 0usize;
    for script in doc.select("script")? {
        let code = script.text();
        if !code.contains("resetListe()") {
            continue;
        }
        for cmd in code.split(';') {
            if let Some(args) = cmd
                .split_once("creerListe(")
                .and_then(|v| v.1.split_once(')'))
                .map(|v| v.0)
                && let Some((first, last)) = args.split_once(',')
                && let (Ok(a), Ok(b)) = (first.trim().parse::<u32>(), last.trim().parse::<u32>())
            {
                for i in a..=b {
                    if result.len() >= count {
                        break;
                    }
                    result.push(i.to_string());
                }
            } else if let Some((raw, _)) =
                cmd.split_once("newSP(").and_then(|v| v.1.split_once(')'))
                && result.len() < count
            {
                let name = raw.trim().trim_matches('"');
                if !name.is_empty() {
                    result.push(name.into());
                    delay += 1;
                }
            }
        }
    }
    while result.len() < count {
        result.push((result.len() + 1 - delay).to_string());
    }
    Ok(result)
}
// The count service uses the first text node, excluding nested badges.
// Only reparse the escaped text, never the contents of a nested element.
fn work_title(doc: &Node) -> ResultOf<Option<String>> {
    let Some(heading) = doc.select_first("#titreOeuvre")? else {
        return Ok(None);
    };
    let markup = heading.outer_html();
    let (_, inner) = markup.split_once('>').ok_or(BAD)?;
    let text = inner.split('<').next().ok_or(BAD)?.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let title = Node::parse(text)?.text();
    Ok(Some(title.trim().into()))
}
fn identity(path: &str, sub: &str) -> ResultOf<(Node, String)> {
    let url = format!(
        "{SITE}/{}/{}",
        path.trim_end_matches('/'),
        sub.trim_start_matches('/')
    );
    let doc = page(&url)?;
    let main = select(&doc, "a:has(#imgOeuvre.grayscale)@href")?;
    let mut name = None;
    if let Some(link) = main {
        let other = route(&url, &link)?;
        let main_url = format!("{SITE}/{other}");
        if main_url != url {
            match page(&main_url) {
                Ok(main_doc) => name = work_title(&main_doc)?,
                Err(code) if code == "source.removed" => {}
                Err(code) => return Err(code),
            }
        }
    }
    if name.is_none() {
        name = work_title(&doc)?;
    }
    let name = name.ok_or(BAD)?;
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(DENIED.into());
    }
    Ok((doc, encode(&name)))
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let parts = panels(&page(&format!("{SITE}/{path}"))?)?;
    let start = (n as usize - 1).saturating_mul(2);
    // Use physical chapter IDs for ordering. A special can be nonnumeric
    // or sit between two ranges with different displayed chapter numbers.
    let mut chapters = vec![];
    let mut publication = Publication::default();
    let mut seen = std::collections::BTreeSet::new();
    for (group, sub) in parts.iter().skip(start).take(2) {
        let (doc, title) = identity(path, sub)?;
        if !seen.insert(title.clone()) {
            continue;
        }
        let counts = xhr_json(&format!("{SITE}/{COUNTS}?oeuvre={title}"))?;
        let names = chapter_names(&doc, counts.as_object().ok_or(BAD)?.len())?;
        for (i, name) in names.iter().enumerate() {
            let id = (i + 1).to_string();
            if counts[&id].as_u64().unwrap_or_default() == 0 {
                continue;
            }
            let mut label = format!("Chapitre {name}");
            if !group.is_empty() {
                label.push_str(&format!(" ({group})"));
            }
            let item = chapter(path, &format!("{id}/{title}"), &label, name.parse().ok())?;
            publication.credit(&item, Some(group));
            chapters.push((i, item));
        }
    }
    chapters.sort_by_key(|(position, _)| *position);
    Ok(Index {
        page: ChapterPage {
            chapters: chapters.into_iter().map(|(_, item)| item).collect(),
            has_next_page: start.saturating_add(2) < parts.len(),
        },
        publication,
    })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let (index, title) = id.split_once('/').ok_or(BAD)?;
    decimal(index)?;
    if title.contains(['?', '#', '/', '\\', '&']) {
        return Err(DENIED.into());
    }
    let data = xhr_json(&format!(
        "{SITE}/{COUNTS}?oeuvre={title}&id={index}&title={title}"
    ))?;
    let count = data[index].as_u64().ok_or(BAD)?;
    if count > 1024 {
        return Err(LIMIT.into());
    }
    direct(
        (1..=count)
            .map(|i| format!("{SITE}/s2/scans/{title}/{index}/{i}.jpg"))
            .collect(),
    )
}
