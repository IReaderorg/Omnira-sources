//! Adapted from Keiyoushi src/en/grrlpower. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/panels.rs"]
mod panels;
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use panels::Panels;
use reader::*;

static SITE: Site = Site {
    id: "org.omnira.en.grrlpower",
    name: "Grrl Power Comic",
    origins: &["https://www.grrlpowercomic.com"],
    lang: "en",
    kind: "manga",
    direction: "ltr",
    latest: false,
    nsfw: false,
    description: "Grrl Power by David Barrack. Browse the public archive by year.",
};

omnira_source_sdk::export_extended_source!(Webcomic);

use std::collections::BTreeSet;

// The full archive exceeds the illustrated host's single-work chapter limit.
// Keep a stable edition per calendar year rather than a shifting row window.
impl Strip for Webcomic {
    const NOTES: bool = true;

    fn validate_work(key: &str) -> ResultOf<()> {
        year(key).and_then(|n| {
            if n >= 2010 {
                Ok(())
            } else {
                Err(DENIED.into())
            }
        })
    }

    fn books() -> ResultOf<Vec<BookDetails>> {
        let response = response(&SITE.image("/archive/")?)?;
        let doc = Node::parse(&response.body)?;
        let mut years = BTreeSet::new();
        if let Ok(now) = time::origin_date(&response)
            && let Some(today) = time::wp_before(now + 1000)
            && let Some(current) = today
                .get(..4)
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|y| (2010..=2199).contains(y))
        {
            years.extend(2010..=current);
        }
        for link in doc.select("a[href*='archive_year=']")? {
            let raw = link.attr("href").ok_or(INVALID)?;
            let url = links::absolute(&SITE, "archive/", &raw)?;
            if let Some(value) = url
                .split_once("archive_year=")
                .and_then(|(_, q)| q.split('&').next())
                .and_then(|q| q.parse::<u32>().ok())
                .filter(|y| (2010..=2199).contains(y))
            {
                years.insert(value);
            }
        }
        if years.is_empty() {
            return Err(INVALID.into());
        }
        years
            .into_iter()
            .rev()
            .map(|n| {
                book(
                    &format!("archive/{n}"),
                    &format!("Grrl Power ({n})"),
                    "David Barrack",
                    None,
                )
            })
            .collect()
    }

    fn entries(work: &str, _page: u32) -> ResultOf<Archive> {
        let year = year(work)?;
        let source = format!("archive/?archive_year={year}");
        let doc = document(&source)?;
        let mut entries = vec![];
        let mut date = None;
        for node in doc.select(".archive-date, .archive-date + * > a:first-child")? {
            if node.attr("href").is_none() {
                date = time::month_day_year(&format!("{} {year}", node.text()));
                continue;
            }
            let path = href(&source, &node)?;
            if !path.starts_with("comic/") && !path.starts_with("archives/comic/") {
                return Err(DENIED.into());
            }
            entries.push(chapter(work, path, &node.text(), date.take())?);
        }
        entries.sort_by_key(|e| e.item.date_upload);
        Ok(panels::archive(entries, false))
    }

    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let doc = document(path)?;
        let mut out = vec![];
        let mut panels = Panels::new(path, &doc)?;
        for img in doc.select("div#comic img")? {
            panels.append(&img, &mut out)?;
        }
        if notes() {
            for entry in doc.select(".entry")? {
                text(&mut out, &entry.text())?;
            }
        }
        Ok(out)
    }
}
