//! Japanese chapters 1–8 from Hiroshi Seo's noncommercial release.
//! The guest describes the publication locally. Only the reader fetches pages.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure},
    content::{Page, Part, Request, Segment, Track, Work},
    protocol::*,
};

#[cfg(test)]
mod tests;

const SITE: &str = "https://seotch.wordpress.com";
const BOOK: &str = "https://seotch.wordpress.com/ubunchu/";
const WORK: &str = "ubunchu/";
const RAW: &str = "https://raw.githubusercontent.com";
const REV: &str = "f3c6473206a8a8b6f1a946e8c60b4cdaff5ea71b";
const AUTHOR: &str = "Hiroshi Seo (Seotch)";
const PUBLISHER: &str = "ASCII MEDIA WORKS Inc.";
const TITLE: &str = "Ubunchu! (うぶんちゅ！) · Japanese";
const ABOUT: &str = "Japanese chapters 1–8 by Hiroshi Seo. CC BY-NC 3.0. Noncommercial use only.";

// Author's article dates and episode titles. The release directories and
// filename widths changed during the run. Never form a URL from a supplied key.
const EPISODES: [(&str, &str); 8] = [
    ("2009/04/04", "Ubunchu has come along!"),
    ("2009/05/26", "CLI with gnomes!"),
    ("2009/11/25", "Time for the Forums to debut?"),
    ("2010/01/04", "The Three Bunnies"),
    ("2010/02/20", "Big Sister Arrives!"),
    ("2011/05/27", "A Perfect Day for Koala"),
    ("2010/09/05", "The Ultimate Installfest!"),
    ("2011/05/27", "Have You Mooed Today?"),
];

fn chapters() -> impl Iterator<Item = (u8, String, String)> {
    (1u8..).zip(EPISODES).map(|(n, (date, title))| {
        (
            n,
            format!("{SITE}/{date}/ubunchu{n:02}/"),
            format!("{n}. {title}"),
        )
    })
}

fn images(n: u8) -> impl Iterator<Item = (u8, String)> {
    let separator = if n <= 3 { '_' } else { '-' };
    let width = if n <= 2 { 2 } else { 4 };
    let folder = format!(
        "{RAW}/ubunchu-translators/ubunchu/{REV}/chapters/{n:02}/ubunchu{n:02}_ja{separator}release"
    );
    (0..12).map(move |i| {
        // The original second chapter ships its opening page under this name.
        let prefix = if n == 2 && i == 0 { 1 } else { n };
        (
            i + 1,
            format!("{folder}/ubunchu{prefix:02}_{i:0width$}.png"),
        )
    })
}

#[derive(Default)]
struct Ubunchu;

nextreader_source_sdk::export_extended_source!(Ubunchu);

impl Source for Ubunchu {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.local.ubunchu".into(),
            name: "Ubunchu!".into(),
            lang: "ja".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.into(), RAW.into()],
            supports_latest: false,
            description: ABOUT.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: "Ubunchu!".into(),
        }]
    }

    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if listing != "popular" {
            return Err("source.unsupported".into());
        }
        self.search("", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !filters.is_empty() {
            return Err("source.unsupported".into());
        }
        if page == 0 || query.len() > 512 {
            return Err("source.limit".into());
        }
        let mut books = Vec::new();
        if page == 1
            && "ubunchu! うぶんちゅ！ ubuntu hiroshi seo seotch 瀬尾浩史"
                .contains(&query.trim().to_lowercase())
        {
            books.push(BookItem {
                key: BOOK.into(),
                title: TITLE.into(),
                author: Some(AUTHOR.into()),
                cover_url: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        if key != BOOK {
            return Err("source.permission".into());
        }
        Ok(BookDetails {
            key: BOOK.into(),
            title: TITLE.into(),
            author: Some(AUTHOR.into()),
            description: Some(format!(
                "Three students discover Ubuntu in their school computer club. {ABOUT}\nPublisher: {PUBLISHER}\n{BOOK}\nhttps://creativecommons.org/licenses/by-nc/3.0/\nOriginal pages: https://github.com/ubunchu-translators/ubunchu"
            )),
            cover_url: None,
            status: None,
            genres: vec!["Manga".into()],
        })
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        if key != BOOK {
            return Err("source.permission".into());
        }
        let chapters = match page.unwrap_or(1) {
            0 => return Err("source.limit".into()),
            1 => chapters()
                .map(|(n, key, title)| ChapterItem {
                    key,
                    title,
                    number: Some(f32::from(n)),
                    date_upload: None,
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(ChapterPage {
            chapters,
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        let (n, _, _) = chapters()
            .find(|(_, link, _)| link == key)
            .ok_or("source.permission")?;
        Ok(images(n)
            .map(|(page, url)| ChapterPageContent::ImageUrl {
                url,
                alt: Some(format!("Ubunchu! {n} · {page}")),
            })
            .collect())
    }
}

impl ExtendedSource for Ubunchu {
    fn capabilities(&self) -> Vec<Capability> {
        vec![CONTENT.optional()]
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        if request.work_key != WORK || request.cursor.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let mut work = Work {
            key: WORK.into(),
            kind: "manga".into(),
            title: TITLE.into(),
            language: Some("ja".into()),
            ..Work::default()
        };
        for (n, _, title) in chapters() {
            let key = format!("chapter/{n:02}");
            if request
                .part_key
                .as_ref()
                .is_some_and(|wanted| wanted != &key)
            {
                continue;
            }
            let mut part = Part {
                key,
                title,
                kind: "chapter".into(),
                number: Some(n.to_string()),
                language: Some("ja".into()),
                publisher: Some(PUBLISHER.into()),
                direction: Some("rtl".into()),
                ..Part::default()
            };
            if request.part_key.is_some() {
                for (page, url) in images(n) {
                    let label = format!("Ubunchu! {n} · {page}");
                    let mut track = Track::file(&format!("image-{page}"), "image", &label, url);
                    // Licensed originals only. The reader still requires explicit consent to save.
                    track.download = true;
                    part.segments.push(Segment {
                        key: format!("page-{page}"),
                        kind: "image".into(),
                        alt: Some(label),
                        tracks: vec![track],
                        ..Segment::default()
                    });
                }
            }
            work.parts.push(part);
        }
        if work.parts.is_empty() {
            return Err(Failure::Permission);
        }
        Ok(work.into())
    }
}
