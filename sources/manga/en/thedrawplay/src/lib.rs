//! Adapted from Keiyoushi src/en/thedrawplay. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/panels.rs"]
mod panels;
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use panels::Panels;
use reader::*;

static SITE: Site = Site {
    id: "org.omnira.en.thedrawplay",
    name: "The Draw Play",
    origins: &["https://www.thedrawplay.com"],
    lang: "en",
    kind: "manga",
    direction: "ltr",
    latest: false,
    nsfw: false,
    description: "The Draw Play by Dave Rappoccio. Annual strip collections and bonus panels.",
};

omnira_source_sdk::export_extended_source!(Webcomic);

const ARCHIVE: &str = "archive/";

fn heading(node: &Node) -> ResultOf<u32> {
    year(&format!("{ARCHIVE}{}", node.text().trim()))
}

impl Strip for Webcomic {
    const NOTES: bool = true;

    fn validate_work(key: &str) -> ResultOf<()> {
        year(key).map(|_| ())
    }

    fn books() -> ResultOf<Vec<BookDetails>> {
        let mut years = std::collections::BTreeSet::new();
        for heading_node in document(ARCHIVE)?.select("h3.year-title")? {
            years.insert(heading(&heading_node)?);
        }
        if years.is_empty() {
            return Err(INVALID.into());
        }
        years
            .into_iter()
            .rev()
            .map(|n| {
                book(
                    &format!("{ARCHIVE}{n}"),
                    &format!("{} ({n})", SITE.name),
                    "Dave Rappoccio",
                    Some("/wp-content/uploads/2025/09/cropped-SiteLogo.png"),
                )
            })
            .collect()
    }

    fn entries(work: &str, _page: u32) -> ResultOf<Archive> {
        let year = year(work)?;
        // Avoid parsing thousands of strips from other year tables on every
        // selected read. Each archive heading must own exactly one table.
        let doc = document(ARCHIVE)?;
        let years = doc.select("h3.year-title")?;
        let tables = doc.select("h3.year-title + table")?;
        if years.len() != tables.len() {
            return Err(INVALID.into());
        }
        let mut selected = None;
        for (label, table) in years.into_iter().zip(tables) {
            if heading(&label)? == year && selected.replace(table).is_some() {
                return Err(INVALID.into());
            }
        }
        let mut entries = vec![];
        let mut date = None;
        for node in selected
            .ok_or(DENIED)?
            .select("td.archive-date, td.archive-title > a")?
        {
            if node.attr("href").is_none() {
                date = time::month_day_year(&format!("{} {year}", node.text()));
                continue;
            }
            let path = href(ARCHIVE, &node)?;
            if !path.starts_with("comic/") {
                return Err(DENIED.into());
            }
            entries.push(chapter(work, path, &node.text(), date.take())?);
        }
        Ok(panels::archive(entries, false))
    }

    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let doc = document(path)?;
        let mut panels = Panels::new(path, &doc)?;
        let post = doc.select_first(".post-title")?.map(|v| v.text());
        let mut out = vec![];
        for img in doc.select("#comic img")? {
            if panels.append(&img, &mut out)?
                && let Some(caption) = img.attr("title").filter(|t| Some(t) != post.as_ref())
            {
                text(&mut out, &caption)?;
            }
        }
        let include_notes = notes();
        if let Some(entry) = doc.select_first(".post-content .entry")? {
            // Normal posts and multi-panel draft posts share the same archive.
            // Only the text blocks are optional. Never drop the bonus artwork.
            for block in entry.select(".entry > *")? {
                for img in block.select("img")? {
                    panels.append(&img, &mut out)?;
                }
                if include_notes {
                    text(&mut out, &block.text())?;
                }
            }
        }
        Ok(out)
    }
}
