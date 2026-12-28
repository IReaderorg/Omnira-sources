//! Independent ABI 1 guest. Search and review are local. Resolve a selected
//! document through Commons before either online reading or offline storage.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Segment, Track, Work},
    protocol::*,
};

mod catalog;
mod imageinfo;
#[cfg(test)]
mod tests;
use catalog::{SERIES, Scan, Series};

const SITE: &str = "https://commons.wikimedia.org";
const THUMBS: &str = "https://thumb.wikimedia.org/wikipedia/commons/thumb";

#[derive(Default)]
struct Commons;

nextreader_source_sdk::export_extended_source!(Commons);

fn series(key: &str) -> Result<&'static Series, Failure> {
    SERIES
        .iter()
        .find(|s| s.key == key)
        .ok_or(Failure::Permission)
}

fn relative(key: &str) -> Result<&str, Failure> {
    key.strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(Failure::Permission)
}

impl Source for Commons {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.local.commons".into(),
            name: "Commons Comics".into(),
            lang: "multi".into(),
            version: 2,
            nsfw: false,
            base_urls: vec![SITE.into(), "https://thumb.wikimedia.org".into()],
            supports_latest: false,
            description: "Historical Japanese manga and Chinese manhua from Wikimedia Commons. Check each scan’s rights in your region.".into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: "Archive".into(),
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
        listing_id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if listing_id != "popular" {
            return Err(Failure::Unsupported.into());
        }
        catalog::catalog("", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        catalog::catalog(query, page, filters)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        let book = series(relative(key)?)?;
        let first = &book.scans[0];
        let description = format!(
            "{}\nWikimedia Commons lists the scans as public domain. Check local rights before saving.\n{SITE}/wiki/Special:Redirect/page/{}",
            book.credit, first.id
        );
        Ok(BookDetails {
            key: key.into(),
            title: book.title.into(),
            author: book.author.map(String::from),
            description: Some(description),
            cover_url: Some(first.fetch()?),
            genres: vec![book.kind.into()],
            status: None,
        })
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let book = series(relative(key)?)?;
        if page == Some(0) {
            return Err(Failure::InvalidResponse.into());
        }
        let chapters = if page.unwrap_or(1) == 1 {
            book.scans
                .iter()
                .enumerate()
                .map(|(i, p)| ChapterItem {
                    key: format!("{SITE}/{}", p.key()),
                    title: p.label(),
                    number: Some((i + 1) as f32),
                    date_upload: None,
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(ChapterPage {
            chapters,
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let path = relative(key)?;
        let part = SERIES
            .iter()
            .flat_map(|s| s.scans)
            .find(|p| p.key() == path)
            .ok_or(Failure::Permission)?;
        if !part.offline() {
            return Err("source.limit".into());
        }
        let template = part.fetch()?;
        Ok(part
            .urls(&template)
            .into_iter()
            .enumerate()
            .map(|(i, url)| ChapterPageContent::ImageUrl {
                url,
                alt: Some(format!("{} · Scan {}", part.title, i + 1)),
            })
            .collect())
    }
}

impl Scan {
    fn part(&self, lang: &str) -> Part {
        Part {
            key: self.key(),
            kind: "chapter".into(),
            title: self.label(),
            language: Some(lang.into()),
            ..Part::default()
        }
    }

    fn segments(&self, template: &str) -> Vec<Segment> {
        self.urls(template)
            .into_iter()
            .enumerate()
            .map(|(i, url)| {
                let n = i + 1;
                let mut track =
                    Track::file(&format!("image-{n}"), "image", &format!("Scan {n}"), url);
                track.download = self.offline();
                Segment {
                    key: format!("page-{n}"),
                    kind: "image".into(),
                    tracks: vec![track],
                    ..Segment::default()
                }
            })
            .collect()
    }
}

impl ExtendedSource for Commons {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
        ]
    }

    fn content(&self, query: &Request) -> Result<Page, Failure> {
        if query.part_key.is_some() || query.cursor.is_some() || query.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let book = series(&query.work_key)?;
        let mut work = Work::illustrated_catalog(book.key, book.kind, book.title);
        work.language = Some(book.lang.into());
        Ok(work.into())
    }

    fn resolve(&self, query: &Request) -> Result<Page, Failure> {
        if query.cursor.is_some() || query.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let book = series(&query.work_key)?;
        let mut work = Work {
            key: book.key.into(),
            kind: book.kind.into(),
            title: book.title.into(),
            language: Some(book.lang.into()),
            ..Work::default()
        };
        let sections = book.scans;
        if let Some(key) = &query.part_key {
            let selected = sections
                .iter()
                .find(|v| v.key() == *key)
                .ok_or(Failure::Permission)?;
            let mut part = selected.part(book.lang);
            let template = selected.fetch()?;
            part.segments = selected.segments(&template);
            work.parts.push(part);
        } else {
            work.parts = sections.iter().map(|v| v.part(book.lang)).collect();
        }
        Ok(work.into())
    }
}
