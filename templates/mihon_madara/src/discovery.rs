//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d,
//! MadaraBase, MadaraNoAjax, Madara and the site-specific related lists.
use super::*;
use omnira_source_sdk::discovery as d;
use std::collections::{BTreeMap, BTreeSet};

fn offers_related(c: &Madara, site: &Site) -> bool {
    if site.id == "org.omnira.es.manhwaonline" || site.provider() == "kensscan" {
        return true;
    }
    !site.single_series()
        && (!c.genres.is_empty() || c.route == "noindexscan")
        && !matches!(
            site.provider(),
            "goodtoon"
                | "nhentaiyaoi"
                | "allporncomic"
                | "aquamanga"
                | "cartoonporn"
                | "lgbtics"
                | "madaradex"
                | "manhuausunoriginal"
                | "manhwatoon"
                | "dragontranslationorg"
                | "mangasnosekai"
                | "taurusfansub"
                | "topcomicporno"
                | "topcomicpornonet"
                | "mabrute"
                | "arthurscan"
                | "covenscan"
                | "mangasuper"
                | "jellycomics"
                | "cocomic"
        )
}

pub(super) fn available(c: &Madara, s: &Site) -> bool {
    routes::series_links(c, s) || offers_related(c, s)
}

// YiiMadara, YiiManga, Manhuarm and ZinMangaArt take the first two
// path components of a series or chapter link and discard query data.
fn parent(s: &Site, raw: &str, directory: &str, slash: bool) -> ResultOf<String> {
    let clean = raw.split(['?', '#']).next().ok_or(DENIED)?;
    let mut components = path_key(s.base, clean)?.split('/');
    if components.next() != Some(directory) {
        return Err(DENIED.into());
    }
    let name = slug(components.next().ok_or(DENIED)?)?;
    let link = format!(
        "{}/{directory}/{name}{}",
        s.base,
        if slash { "/" } else { "" }
    );
    s.path(&link)?;
    Ok(link)
}

pub(super) fn direct(reader: &dyn Reader, s: &Site, url: &str) -> ResultOf<BookItem> {
    let key = parent(
        s,
        url,
        reader.direct_directory().ok_or(UNSUPPORTED)?,
        reader.trailing_slash(),
    )?;
    let book = reader.details(s, &key)?;
    Ok(BookItem {
        key,
        title: book.title,
        author: book.author,
        cover_url: book.cover_url,
    })
}

pub(super) fn dispatch(
    reader: &dyn Reader,
    s: &Site,
    req: &d::Request,
) -> Result<d::Response, Failure> {
    let madara = reader.madara_discovery();
    let links =
        reader.direct_directory().is_some() || madara.is_some_and(|c| routes::series_links(c, s));
    let related_enabled =
        reader.recommendations().is_some() || madara.is_some_and(|c| offers_related(c, s));
    if !links && !related_enabled {
        return Err(Failure::Unsupported);
    }
    let query = match req {
        d::Request::Schema => {
            let mut sections = Vec::new();
            if links {
                sections.push(d::Choice::new("series", "directLink", "Open series link"));
            }
            if related_enabled {
                sections.push(d::Choice::new("related", "related", "Related titles"));
            }
            return Ok(d::Response::Schema(d::Schema {
                sections,
                ..Default::default()
            }));
        }
        d::Request::Query(q) => q,
    };
    if query.cursor.is_some() {
        return Err(Failure::Unsupported);
    }
    let books = match query.section.as_str() {
        "series" if reader.direct_directory().is_some() && query.book_url.is_none() => {
            let raw = query.query.as_deref().ok_or(Failure::Permission)?;
            vec![direct(reader, s, raw).map_err(failure)?]
        }
        "series" if links && query.book_url.is_none() => {
            let c = madara.ok_or(Failure::Unsupported)?;
            let url = query.query.as_deref().ok_or(Failure::Permission)?;
            let path =
                path_key(s.base, url.split(['?', '#']).next().unwrap_or("")).map_err(failure)?;
            let folder = if c.route == "noindexscan" {
                "manga"
            } else {
                c.directory
            };
            if path.split('/').next() != Some(folder) {
                return Err(Failure::Permission);
            }
            routes::linked(c, s, url, 1)
                .map_err(failure)?
                .ok_or(Failure::Unsupported)?
                .books
        }
        "related" if related_enabled => {
            let key = query.book_url.as_deref().ok_or(Failure::Permission)?;
            s.path(key).map_err(failure)?;
            if let Some(handler) = reader.recommendations() {
                handler(s, key).map_err(failure)?
            } else {
                related(madara.ok_or(Failure::Unsupported)?, s, key).map_err(failure)?
            }
        }
        _ => return Err(Failure::Unsupported),
    };
    let current = query
        .book_url
        .as_deref()
        .map(|u| s.path(u))
        .transpose()
        .map_err(failure)?;
    let mut seen = BTreeSet::new();
    let mut items = Vec::new();
    for book in books {
        let key = s.path(&book.key).map_err(failure)?.to_owned();
        if Some(key.as_str()) == current
            || book.title.trim().is_empty()
            || !seen.insert(key.clone())
        {
            continue;
        }
        items.push(d::Item {
            key,
            kind: "manga".into(),
            title: book.title,
            author: book.author,
            book_url: book.key,
            cover_url: book.cover_url.filter(|u| origin(u).ok() == Some(s.origin)),
            ..Default::default()
        });
        if items.len() == 128 {
            break;
        }
    }
    Ok(d::Response::Page(d::Page {
        items,
        ..Default::default()
    }))
}

fn related(c: &Madara, s: &Site, key: &str) -> ResultOf<Vec<BookItem>> {
    let url = s.reader_url(key)?;
    let doc = s.get(&url)?;
    if s.provider() == "kensscan" {
        return cards(
            s,
            &doc,
            &url,
            ".manga-related-section div.manga-item",
            c.link,
            "img",
        );
    }
    if s.id == "org.omnira.es.manhwaonline" {
        let mut books = Vec::new();
        for rec in doc.select("a.mo-rec")? {
            let Some(title) = text(&rec, ".mo-rec__t")? else {
                continue;
            };
            let Some(href) = rec.attr("href") else {
                continue;
            };
            let key = s.series_link(&url, &href)?;
            let cover_url = attr(&rec, "img", "src")?
                .and_then(|v| absolute(&url, &v).ok())
                .and_then(|u| routes::thumbnail(s, u, false));
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url,
            });
        }
        return Ok(books);
    }
    let genres = genres(c, s, &doc, &url)?;
    if genres.is_empty() {
        return Ok(Vec::new());
    }
    if c.html {
        let mut archives = Vec::new();
        for (slug, url) in genres {
            let books = if c.route == "noindexscan" {
                let filter = FilterValue {
                    id: "genre".into(),
                    value: slug,
                };
                other::portuguese(c, s, "", 1, "", &[filter])?.books
            } else {
                cards(s, &s.get(&url)?, &url, c.rows, c.link, "img")?
            };
            archives.push(books);
        }
        return Ok(ranked(archives, key));
    }
    let id = wordpress::post_id(&doc)?;
    let body = recommendation_body(c, &id, &genres);
    let endpoint = format!("{}/wp-admin/admin-ajax.php", s.base);
    let archive = document(&s.request(post(&endpoint, &body))?.body)?;
    let mut books = cards(s, &archive, &endpoint, c.rows, c.link, "img")?;
    if s.provider() == "hentai20ink" && s.language != "multi" {
        books.retain(|book| (s.language == "ko") == book.title.ends_with(" Raw"));
    }
    Ok(books)
}

fn genres(c: &Madara, s: &Site, doc: &Node, page: &str) -> ResultOf<Vec<(String, String)>> {
    let mut routes = Vec::new();
    let mut seen = BTreeSet::new();
    if c.route == "noindexscan" {
        for row in doc.select(".mch-work__metadata div")? {
            if text(&row, "dt")?
                .as_deref()
                .map(|v| v.trim_end_matches(':'))
                != Some("Gêneros")
            {
                continue;
            }
            for a in row.select("dd a")? {
                let Some(href) = a.attr("href") else {
                    continue;
                };
                let href = absolute(page, &href)?;
                if origin(&href)? != s.origin {
                    continue;
                }
                let Some(value) = href
                    .split_once('?')
                    .and_then(|(_, q)| q.split('&').find_map(|v| v.strip_prefix("genero=")))
                else {
                    continue;
                };
                if slug(value).is_ok() && !value.contains(',') && seen.insert(value.to_owned()) {
                    routes.push((value.to_owned(), href));
                }
            }
        }
    } else {
        for link in doc.select(c.genres)? {
            let Some(href) = link.attr("href") else {
                continue;
            };
            let Ok(mut url) = absolute(page, &href) else {
                continue;
            };
            url.truncate(url.find(['?', '#']).unwrap_or(url.len()));
            if s.provider() == "fastestmanga"
                && let Ok(path) = path_key(s.origin, &url)
                && path.starts_with("manga-genre/")
            {
                url = format!("{}/{path}/", s.base);
            }
            let Ok(path) = path_key(s.base, &url) else {
                continue;
            };
            let Some((prefix, name)) = path.rsplit_once('/') else {
                continue;
            };
            if c.html
                && prefix != c.genre
                && !matches!(prefix, "manga-genre" | "manga-tag" | "genre" | "tag")
            {
                continue;
            }
            if seen.insert(name.to_owned()) {
                routes.push((name.to_owned(), url));
            }
        }
    }
    Ok(specific(routes))
}

fn specific(mut genres: Vec<(String, String)>) -> Vec<(String, String)> {
    let specific = |v: &(String, String)| {
        !matches!(
            v.0.to_ascii_lowercase().as_str(),
            "manga" | "manhwa" | "manhua" | "webtoon"
        )
    };
    if genres.iter().any(specific) {
        genres.retain(specific);
    }
    genres.truncate(3);
    genres
}

fn ranked(archives: Vec<Vec<BookItem>>, current: &str) -> Vec<BookItem> {
    let mut scores: BTreeMap<String, (usize, usize, BookItem)> = BTreeMap::new();
    for (index, book) in archives.into_iter().flatten().enumerate() {
        let key = book.key.trim_end_matches('/');
        if key == current.trim_end_matches('/') {
            continue;
        }
        scores.entry(key.to_owned()).or_insert((0, index, book)).0 += 1;
    }
    let mut scores: Vec<_> = scores.into_values().collect();
    scores.sort_by_key(|(hits, index, _)| (std::cmp::Reverse(*hits), *index));
    scores
        .into_iter()
        .take(25)
        .map(|(_, _, book)| book)
        .collect()
}

fn recommendation_body(c: &Madara, id: &str, genres: &[(String, String)]) -> String {
    let mut form = Form::default();
    form.add("action", "madara_load_more");
    form.add("page", "0");
    form.add("template", c.template);
    form.add("vars[posts_per_page]", &c.size.to_string());
    form.add("vars[template]", "archive");
    form.add("vars[post_type]", "wp-manga");
    form.add("vars[post_status]", "publish");
    form.add("vars[orderby]", "rand");
    form.add("vars[sidebar]", "right");
    form.add("vars[manga_archives_item_layout]", "big_thumbnail");
    form.add("vars[post__not_in][0]", id);
    form.add("vars[tax_query][0][taxonomy]", "wp-manga-genre");
    form.add("vars[tax_query][0][field]", "slug");
    for (i, (name, _)) in genres.iter().enumerate() {
        form.add(&format!("vars[tax_query][0][terms][{i}]"), name);
    }
    form.body()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommendations_exclude_current_and_rank_with_stable_ties() {
        let item = |key: &str| BookItem {
            key: key.into(),
            title: key.into(),
            author: None,
            cover_url: None,
        };
        let result = ranked(
            vec![
                vec![item("manga/current/"), item("manga/y/"), item("manga/b/")],
                vec![item("manga/b"), item("manga/a/")],
            ],
            "manga/current",
        );
        assert_eq!(
            result.iter().map(|v| v.key.as_str()).collect::<Vec<_>>(),
            ["manga/b/", "manga/y/", "manga/a/"]
        );
    }

    #[test]
    fn specific_genres_win_and_the_post_excludes_the_source_title() {
        let genres = specific(
            ["Manga", "snow", "sun", "rain", "fog"]
                .map(|v| (v.into(), format!("/genre/{v}/")))
                .into(),
        );
        let body = recommendation_body(&Madara::default(), "32", &genres);
        assert_eq!(genres.len(), 3);
        assert!(body.contains("vars%5Bpost__not_in%5D%5B0%5D=32"));
        assert!(body.contains("%5Bterms%5D%5B2%5D=rain"));
        assert!(!body.contains("=Manga") && !body.contains("=fog"));
    }
}

#[cfg(test)]
mod parent_links {
    use super::*;

    #[test]
    fn chapter_import_uses_only_registered_directory_and_series() {
        let site = Site {
            id: "org.omnira.en.example",
            name: "Sample",
            language: "en",
            origin: "https://fixture.example",
            base: "https://fixture.example",
            nsfw: false,
            latest: false,
        };
        let source = "https://fixture.example/manga/birds/chapter-4/?page=7#top";
        assert_eq!(
            parent(&site, source, "manga", false).as_deref(),
            Ok("https://fixture.example/manga/birds")
        );
        assert!(parent(&site, source, "title", true).is_err());
        assert!(parent(&site, "https://foreign.example/manga/birds", "manga", true).is_err());
    }
}
