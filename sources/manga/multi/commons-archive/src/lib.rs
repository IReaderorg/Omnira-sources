//! Only the public library scans admitted by the Commons catalog are eligible.
//! The revision identifies the work. Never resolve a replacement by its title.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Request, Work},
    protocol::*,
    simple::encode_query_component,
    templates::media::Edition,
};
use serde_json::Value;

mod catalog;
use catalog::*;
#[cfg(test)]
mod tests;

const SITE: &str = "https://commons.wikimedia.org";

#[derive(Default)]
struct Archive;

nextreader_source_sdk::export_extended_source!(Archive);

fn relative(key: &str) -> Result<&str, Failure> {
    key.strip_prefix(SITE)
        .and_then(|path| path.strip_prefix('/'))
        .ok_or(Failure::Permission)
}

impl Scan {
    fn label(&self) -> String {
        format!("{} · {} pages", self.title, self.pages)
    }
}

impl Source for Archive {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.local.commons.archive".into(),
            name: "Commons Comic Archive".into(),
            lang: "multi".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.into(), "https://thumb.wikimedia.org".into()],
            supports_latest: false,
            description: "Search historical Japanese manga and Chinese manhua scans on Wikimedia Commons. Search terms go to Commons. Check local rights.".into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: "Library scans".into(),
        }]
    }

    fn filters(&self) -> Vec<FilterDef> {
        [
            ("language", "Language", ["all", "ja", "zh"]),
            ("format", "Format", ["all", "manga", "manhua"]),
        ]
        .into_iter()
        .map(|(id, label, values)| FilterDef::Select {
            id: id.into(),
            label: label.into(),
            options: values.into_iter().map(String::from).collect(),
        })
        .collect()
    }

    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if listing != "popular" {
            return Err(Failure::Unsupported.into());
        }
        catalog::list("", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        catalog::list(query, page, filters)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        let (id, kind) = identity(relative(key)?)?;
        let (scan, row) = Scan::fetch(id, Some(kind))?;
        let cover = scan.template(&row)?.to_owned();
        let note = if scan.offline() {
            "Check local rights before saving."
        } else {
            "Online reading only."
        };
        Ok(BookDetails {
            key: key.into(),
            title: scan.title,
            author: None,
            cover_url: Some(cover),
            description: Some(format!(
                "{} · {} scanned pages\nWikimedia Commons lists this file as public domain. {note}\n{SITE}/wiki/Special:PermanentLink/{id}",
                scan.library, scan.pages
            )),
            genres: vec![kind.label().into()],
            status: None,
        })
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let (id, kind) = identity(relative(key)?)?;
        if page == Some(0) {
            return Err(Failure::InvalidResponse.into());
        }
        let mut chapters = Vec::new();
        if page.unwrap_or(1) == 1 {
            let (scan, _) = Scan::fetch(id, Some(kind))?;
            chapters.push(ChapterItem {
                key: format!("{SITE}/{REV}/{id}"),
                title: scan.label(),
                number: Some(1.0),
                date_upload: None,
            });
        }
        Ok(ChapterPage {
            chapters,
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let id = revision(relative(key)?)?;
        let (scan, row) = Scan::fetch(id, None)?;
        if !scan.offline() {
            return Err("source.limit".into());
        }
        Ok(scan
            .urls(&row)?
            .into_iter()
            .enumerate()
            .map(|(index, url)| ChapterPageContent::ImageUrl {
                url,
                alt: Some(format!("{} · Page {}", scan.title, index + 1)),
            })
            .collect())
    }
}

impl ExtendedSource for Archive {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
        ]
    }

    fn content(&self, query: &Request) -> Result<Page, Failure> {
        if query.part_key.is_some() || query.asset_key.is_some() || query.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let (_, kind) = identity(&query.work_key)?;
        let mut work =
            Work::illustrated_catalog(&query.work_key, kind.label(), "Commons Comic Archive");
        work.language = Some(kind.lang().into());
        Ok(work.into())
    }

    fn resolve(&self, query: &Request) -> Result<Page, Failure> {
        if query.asset_key.is_some() || query.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let (id, kind) = identity(&query.work_key)?;
        let key = format!("{REV}/{id}");
        if query.part_key.as_ref().is_some_and(|part| part != &key) {
            return Err(Failure::Permission);
        }
        let (scan, row) = Scan::fetch(id, Some(kind))?;
        // The scans use document order. The catalog does not declare a binding direction.
        let edition = Edition {
            work_kind: kind.label(),
            direction: None,
            language: Some(kind.lang()),
            ..Edition::manga()
        };
        let mut part = edition.part(&key, &scan.label(), Vec::new());
        if query.part_key.is_some() {
            part.segments = edition.numbered_images(0, scan.urls(&row)?)?;
            for track in part
                .segments
                .iter_mut()
                .flat_map(|segment| &mut segment.tracks)
            {
                track.download = scan.offline();
            }
        }
        Ok(edition
            .work(&query.work_key, &scan.title, vec![part])
            .into())
    }
}
