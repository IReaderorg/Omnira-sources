//! Adapted from Keiyoushi src/en/saturdaymorningbreakfastcomics. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/panels.rs"]
mod panels;
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use panels::Panels;
use reader::*;

static SITE: Site = Site {
    id: "org.omnira.en.saturdaymorningbreakfastcomics",
    name: "Saturday Morning Breakfast Comics",
    origins: &["https://smbc-comics.com"],
    lang: "en",
    kind: "manga",
    direction: "ltr",
    latest: false,
    nsfw: false,
    description: "SMBC by Zach Weinersmith. Annual strip collections, captions and aftercomics.",
};

omnira_source_sdk::export_extended_source!(Webcomic);

const ARCHIVE: &str = "comic/archive";

// Upstream documents HTTP 500 on otherwise complete archive and comic pages.
// Accept only this site's expected markup on the requested path. Never follow
// a redirect, use cookies or treat a generic error page as an empty result.
fn page(path: &str) -> ResultOf<Node> {
    let mut request = HostHttpRequest::get(SITE.image(&format!("/{path}"))?);
    request.allow_redirects = false;
    request.use_cookies = false;
    let response = omnira_source_sdk::host::http::request(&request)?;
    if response.final_url != request.url {
        return Err(DENIED.into());
    }
    match response.status {
        200 | 500 if response.body.len() <= 2 * 1024 * 1024 => Node::parse(&response.body),
        200 | 500 => Err(LIMIT.into()),
        401 => Err("source.authentication".into()),
        403 => Err(DENIED.into()),
        404 | 410 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn rows() -> ResultOf<Vec<Node>> {
    let rows = page(ARCHIVE)?.select("option[value*='comic/']")?;
    if rows.is_empty() {
        return Err(INVALID.into());
    }
    Ok(rows)
}

fn publication(s: &str) -> ResultOf<(u32, &str, &str)> {
    let (date, title) = s.split_once(" - ").ok_or(INVALID)?;
    let n = date.split_whitespace().last().ok_or(INVALID)?;
    Ok((year(&format!("archive/{n}"))?, date, title))
}

impl Strip for Webcomic {
    fn validate_work(key: &str) -> ResultOf<()> {
        year(key).map(|_| ())
    }

    fn books() -> ResultOf<Vec<BookDetails>> {
        let mut years = std::collections::BTreeSet::new();
        for row in rows()? {
            years.insert(publication(row.text().trim())?.0);
        }
        years
            .into_iter()
            .rev()
            .map(|n| {
                book(
                    &format!("archive/{n}"),
                    &format!("{} ({n})", SITE.name),
                    "Zach Weinersmith",
                    None,
                )
            })
            .collect()
    }

    fn entries(work: &str, _page: u32) -> ResultOf<Archive> {
        let selected = year(work)?;
        let mut entries = vec![];
        for (index, node) in rows()?.into_iter().enumerate() {
            let caption = node.text();
            let (n, date, title) = publication(caption.trim())?;
            if n != selected {
                continue;
            }
            let path = links::path(&SITE, "", &node.attr("value").ok_or(INVALID)?)?;
            if !path.starts_with("comic/") || path == ARCHIVE {
                return Err(DENIED.into());
            }
            let mut row = chapter(work, path, title, time::month_day_year(date))?;
            row.item.number = Some((index + 1) as f32);
            entries.push(row);
        }
        Ok(panels::archive(entries, false))
    }

    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let doc = page(path)?;
        let strip = doc.select_first("img#cc-comic")?.ok_or(INVALID)?;
        let mut result = vec![];
        let mut panels = Panels::new(path, &doc)?;
        if !panels.append(&strip, &mut result)? {
            return Err(INVALID.into());
        }
        if let Some(caption) = strip.attr("title") {
            text(&mut result, &caption)?;
        }
        for bonus in doc.select("#aftercomic img")? {
            panels.append(&bonus, &mut result)?;
        }
        Ok(result)
    }
}
