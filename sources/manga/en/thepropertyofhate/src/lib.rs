//! Adapted from Keiyoushi src/en/thepropertyofhate. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use reader::*;

static SITE: Site = Site {
    id: "org.omnira.en.thepropertyofhate",
    name: "The Property of Hate",
    origins: &["https://jolleycomics.com"],
    lang: "en",
    kind: "manga",
    direction: "ltr",
    latest: false,
    nsfw: false,
    description: "The Property of Hate by Sarah Jolley. Chapters and on-demand comic pages.",
};

omnira_source_sdk::export_extended_source!(Webcomic);

use omnira_source_sdk::content::{Segment, Track};
const WORK: &str = "TPoH";
const ROOT: &str = "TPoH/";

fn archive() -> ResultOf<(Node, String)> {
    // The canonical work may point at its current public page. Only one
    // anonymous hop inside this comic is permitted. Never follow a chapter
    // redirect implicitly or forward a query, cookie, or unrelated origin.
    let mut request = HostHttpRequest::get(SITE.image("/TPoH")?);
    request.allow_redirects = false;
    request.use_cookies = false;
    let response = omnira_source_sdk::host::http::request(&request)?;
    if response.final_url != request.url {
        return Err(DENIED.into());
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => {
            Ok((Node::parse(&response.body)?, WORK.into()))
        }
        200 => Err(LIMIT.into()),
        302 => {
            let (_, location) = response
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("location"))
                .ok_or(INVALID)?;
            let route = links::path(&SITE, WORK, location)?;
            if !route.starts_with(ROOT) || route == ROOT {
                return Err(DENIED.into());
            }
            Ok((document(&route)?, route))
        }
        401 => Err("source.authentication".into()),
        403 => Err(DENIED.into()),
        404 | 410 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn options(path: &str) -> ResultOf<Vec<(Node, String, bool)>> {
    let (doc, base) = if path == WORK {
        archive()?
    } else {
        (document(path)?, path.to_owned())
    };
    let mut out = vec![];
    for opt in doc.select("select.jumpbox option")? {
        let value = opt.attr("value").ok_or(INVALID)?;
        if value == "-1" {
            continue;
        }
        let route = links::path(&SITE, &base, &value)?;
        if !route.starts_with(ROOT) || route == ROOT {
            return Err(DENIED.into());
        }
        let bold = opt.attr("style").is_some_and(|s| s.contains("bold"));
        out.push((opt, route, bold));
    }
    Ok(out)
}

impl Strip for Webcomic {
    fn validate_work(key: &str) -> ResultOf<()> {
        if key == WORK {
            Ok(())
        } else {
            Err(DENIED.into())
        }
    }

    fn books() -> ResultOf<Vec<BookDetails>> {
        Ok(vec![book(
            WORK,
            SITE.name,
            "Sarah Jolley",
            Some("/images/Index/tpoh.png"),
        )?])
    }

    fn entries(work: &str, _page: u32) -> ResultOf<Archive> {
        let mut entries = vec![];
        let mut current = None;
        // The trailing slash redirects to the canonical work, not a chapter.
        for (node, route, bold) in options(WORK)? {
            let value = node.text();
            let (path, name) = if bold {
                (route, value.trim())
            } else {
                let (parent, _) = route.rsplit_once('/').ok_or(INVALID)?;
                if let Some(known) = current.as_deref() {
                    if parent != known {
                        return Err(INVALID.into());
                    }
                    continue;
                }
                current = Some(parent.to_owned());
                (
                    format!("{parent}/"),
                    value.split(" : Page").next().ok_or(INVALID)?.trim(),
                )
            };
            if path == ROOT {
                return Err(DENIED.into());
            }
            let n = entries.len() + 1;
            let mut entry = chapter(work, path, &format!("#{n} - {}", label(name)?), None)?;
            entry.item.number = Some(n as f32);
            entries.push(entry);
        }
        Ok(Archive {
            entries,
            more: false,
        })
    }

    fn pages(_path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        // The ABI 1 list cannot represent deferred page documents. Do not
        // fan out hundreds of requests or return HTML links as images.
        Err(UNSUPPORTED.into())
    }

    fn segments(path: &str, asset: Option<&str>) -> ResultOf<Vec<Segment>> {
        let prefix = format!("{}/", path.trim_end_matches('/'));
        let mut seen = std::collections::BTreeSet::new();
        let mut pages = vec![];
        for (_, route, bold) in options(path)? {
            if bold {
                continue;
            }
            let page = route.strip_prefix(&prefix).ok_or(DENIED)?;
            if page.is_empty()
                || page.len() > 80
                || !page
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            {
                return Err(DENIED.into());
            }
            if !seen.insert(route.clone()) || seen.len() > 1024 {
                return Err(INVALID.into());
            }
            // The actual page slug stays bound to its chapter if the jumpbox changes.
            let key = format!("image-{page}");
            if asset.is_some_and(|selected| selected != key) {
                continue;
            }
            let title = format!("Page {page}");
            let track = if asset.is_some() {
                let img = document(&route)?
                    .select_first(".comic_comic > img")?
                    .ok_or(INVALID)?;
                let raw = img.attr("src").ok_or(INVALID)?;
                Track::file(&key, "image", &title, links::absolute(&SITE, &route, &raw)?)
            } else {
                Track::deferred(&key, "image", &title, key.clone())
            };
            pages.push(Segment {
                key: format!("page-{page}"),
                kind: "image".into(),
                tracks: vec![track],
                ..Segment::default()
            });
        }
        if pages.is_empty() {
            return Err(if asset.is_some() { DENIED } else { INVALID }.into());
        }
        Ok(pages)
    }
}
