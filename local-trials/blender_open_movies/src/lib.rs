//! A small, reviewed catalog. No search text or browsing request leaves the guest.
//! The host grants origins and handles transport only after a selection.
use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, Failure},
    content::{Page, Request},
    protocol::*,
    templates::media,
};

mod films;
#[cfg(test)]
mod tests;

const BLENDER: &str = "https://video.blender.org";
const COMMONS: &str = "https://upload.wikimedia.org";
const DURIAN: &str = "https://durian.blender.org";
const TYPES: [&str; 3] = ["All", "Movie", "Series"];

#[derive(Default)]
struct OpenMovies;
nextreader_source_sdk::export_extended_source!(OpenMovies);

impl Source for OpenMovies {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.local.blenderopenmovies".into(),
            name: "Blender Open Movies".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![BLENDER.into(), COMMONS.into(), DURIAN.into()],
            supports_latest: false,
            description: "Independent selection of Big Buck Bunny, Caminandes and Sintel. Credits and Creative Commons terms appear in each title’s details.".into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: "Open movies and series".into(),
        }]
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![FilterDef::Select {
            id: "type".into(),
            label: "Type".into(),
            options: TYPES.into_iter().map(String::from).collect(),
        }]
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
        self.search("", page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if page != 1 || query.len() > 512 {
            return Err(Failure::Unsupported.into());
        }
        let kind = match filters {
            [] => "All",
            [f] if f.id == "type" && TYPES.contains(&f.value.as_str()) => f.value.as_str(),
            _ => return Err(Failure::Unsupported.into()),
        };
        let query = query.trim().to_ascii_lowercase();
        let books = films::CATALOG
            .iter()
            .filter(|film| kind == "All" || kind == film.kind())
            .filter(|film| {
                film.title.to_ascii_lowercase().contains(&query)
                    || film.author.to_ascii_lowercase().contains(&query)
                    || film
                        .parts
                        .iter()
                        .any(|part| part.title.to_ascii_lowercase().contains(&query))
            })
            .map(films::Film::item)
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        let film = films::CATALOG
            .iter()
            .find(|film| film.url() == key)
            .ok_or(Failure::Removed)?;
        let item = film.item();
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            description: Some(film.description.into()),
            genres: vec!["Animation".into(), film.kind().into()],
            status: None,
        })
    }

    fn get_chapters(&self, _: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        Ok(ChapterPage {
            chapters: Vec::new(),
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err(Failure::Unsupported.into())
    }
}

impl ExtendedSource for OpenMovies {
    fn capabilities(&self) -> Vec<Capability> {
        vec![CONTENT.required()]
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        if request.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let film = films::CATALOG
            .iter()
            .find(|film| film.key() == request.work_key)
            .ok_or(Failure::Removed)?;
        media::select_page(request, film.page(), |_| Err(Failure::Unsupported))
    }
}
