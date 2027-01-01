//! Adapted from Keiyoushi src/en/broccolisoup. See NOTICE.
#[path = "../../../../../templates/mihon_webcomic/panels.rs"]
mod panels;
#[path = "../../../../../templates/mihon_webcomic/reader.rs"]
pub mod reader;
use panels::Panels;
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
        let mut links = std::collections::BTreeSet::new();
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
                let label = label(&title.text())?;
                if !links.insert((path.clone(), label.clone(), arc.clone())) {
                    continue;
                }
                let number = path
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .and_then(|s| s.parse::<u32>().ok());
                let mut name = number.map_or_else(String::new, |id| format!("{id}: "));
                name.push_str(&label);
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
        Ok(panels::archive(entries, false))
    }

    fn pages(path: &str) -> ResultOf<Vec<ChapterPageContent>> {
        let doc = document(path)?;
        let mut out = vec![];
        // Comic Fury emits a doubled authority in this site's canonical tag.
        // Match only the exact malformed spelling for the selected same-site
        // path, then use the body for the panel context. All other canonical
        // URLs still pass through the normal identity check.
        let doubled = format!("http://politeandgood.comhttp://politeandgood.com/{path}");
        let canonicals = doc.select("link[rel~=canonical][href]")?;
        let mut panels = if let [canonical] = canonicals.as_slice()
            && canonical.attr("href").as_deref() == Some(doubled.as_str())
        {
            Panels::new(path, &doc.select_first("body")?.ok_or(INVALID)?)?
        } else {
            Panels::new(path, &doc)?
        };
        if path != CAST {
            for img in doc.select("#comic img")? {
                panels.append(&img, &mut out)?;
            }
            return Ok(out);
        }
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
                panels.append(&img, &mut out)?;
            }
        }
        Ok(out)
    }
}
