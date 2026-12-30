//! Adapted from Keiyoushi src/en/broccolisoup. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use reader::*;

static SITE: Site = Site {
    id: "org.omnira.en.broccolisoup",
    name: "Broccoli Soup",
    origins: &["https://politeandgood.com"],
    lang: "en",
    kind: "manga",
    direction: "ltr",
    latest: false,
    nsfw: false,
    description: "Broccoli Soup by Secret Pie. Story arcs and illustrated character profiles.",
};

omnira_source_sdk::export_extended_source!(Webcomic);

const WORK: &str = "comic/archive";
const CAST: &str = "comic-characters";

impl Strip for Webcomic {
    fn validate_work(key: &str) -> ResultOf<()> {
        if key == WORK {
            Ok(())
        } else {
            Err(DENIED.into())
        }
    }

    fn books() -> ResultOf<Vec<BookDetails>> {
        // The site's static cover belongs to its excluded assets directory.
        Ok(vec![book(WORK, SITE.name, "Secret Pie", None)?])
    }

    fn entries(work: &str, _page: u32) -> ResultOf<Archive> {
        let doc = document(WORK)?;
        let mut entries = vec![chapter(work, CAST.into(), "Characters", None)?];
        let mut counters = std::collections::BTreeMap::new();
        for group in doc.select("li.archive-marker")? {
            let arc = group
                .select_first(".archive-header .marker-title")?
                .map(|n| n.text());
            for link in group.select("li.archive-page a")? {
                let Some(title) = link.select_first("span.page-title")? else {
                    continue;
                };
                let path = href(WORK, &link)?;
                if !path.starts_with("comic/") || path == WORK {
                    return Err(DENIED.into());
                }
                let number = path
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .and_then(|s| s.parse::<u32>().ok());
                let mut name = number.map_or_else(String::new, |id| format!("{id}: "));
                name.push_str(&label(&title.text())?);
                if let Some(arc) = arc.as_ref().filter(|arc| !arc.trim().is_empty()) {
                    let pos = counters.entry(arc.clone()).or_insert(0u32);
                    *pos += 1;
                    name.push_str(&format!(" ({arc} #{pos})"));
                }
                let mut entry = chapter(work, path, &name, None)?;
                entry.item.number = number.map(|n| n as f32);
                entries.push(entry);
            }
        }
        if entries.len() == 1 {
            return Err(INVALID.into());
        }
        Ok(Archive {
            entries,
            more: false,
        })
    }

    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let doc = document(path)?;
        if path != CAST {
            return doc
                .select("#comic img")?
                .iter()
                .map(|img| image(path, img))
                .collect();
        }
        let mut out = vec![];
        for section in doc.select("section.static-block")? {
            let figure = section.select_first("figure img")?;
            let body = section.select_first("div.block-content")?;
            if figure.is_none() && body.is_none() {
                continue;
            }
            let mut lines = vec![];
            for node in [section.select_first("h1,h2,h3,h4")?, body]
                .into_iter()
                .flatten()
            {
                let value = node.text();
                if !value.trim().is_empty() {
                    lines.push(value.trim().to_owned());
                }
            }
            text(&mut out, &lines.join("\n"))?;
            if let Some(img) = figure {
                out.push(image(path, &img)?);
            }
        }
        Ok(out)
    }
}
