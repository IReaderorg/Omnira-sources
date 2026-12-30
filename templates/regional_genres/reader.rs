// SPDX-License-Identifier: Apache-2.0
//! Discovery v1 allows 32 sections and 32 actions per page. A genre menu
//! needs no HTTP request. Only selecting a declared action opens its list.
use omnira_regional_video::{Guest, Site};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure},
    content,
    discovery::{Action, Choice, Page, Query, Response, Schema},
    preferences,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue, Listing,
        SourceManifest,
    },
};

type Lists = &'static [(&'static str, &'static str)];
const LIMIT: usize = 32;

fn split(lists: Lists, start: usize) -> Result<(Lists, Lists), Failure> {
    let (feeds, genres) = lists
        .split_at_checked(start)
        .ok_or(Failure::InvalidResponse)?;
    if genres.is_empty() || feeds.len() + genres.len().div_ceil(LIMIT) > LIMIT {
        return Err(Failure::InvalidResponse);
    }
    Ok((feeds, genres))
}

fn group(index: usize) -> String {
    format!("genres-{}", index + 1)
}

fn schema(lists: Lists, start: usize) -> Result<Response, Failure> {
    let (feeds, genres) = split(lists, start)?;
    let mut sections: Vec<_> = feeds
        .iter()
        .map(|&(id, label)| Choice::new(id, "home", label))
        .collect();
    for (i, chunk) in genres.chunks(LIMIT).enumerate() {
        let first = chunk[0].1;
        let label = if chunk.len() == 1 {
            first.to_owned()
        } else {
            format!("{first} … {}", chunk[chunk.len() - 1].1)
        };
        sections.push(Choice::new(group(i), "genres", label));
    }
    Ok(Response::Schema(Schema {
        sections,
        ..Default::default()
    }))
}

enum Selection {
    Menu(Page),
    List(&'static str),
}

fn select(lists: Lists, start: usize, q: &Query) -> Result<Selection, Failure> {
    let (feeds, genres) = split(lists, start)?;
    if let Some(&(key, _)) = feeds.iter().find(|(id, _)| *id == q.section) {
        return q
            .target
            .is_none()
            .then_some(Selection::List(key))
            .ok_or(Failure::Stale);
    }
    let (_, chunk) = genres
        .chunks(LIMIT)
        .enumerate()
        .find(|(i, _)| group(*i) == q.section)
        .ok_or(Failure::Stale)?;
    if let Some(target) = &q.target {
        return chunk
            .iter()
            .find(|(id, _)| id == target)
            .map(|&(id, _)| Selection::List(id))
            .ok_or(Failure::Stale);
    }
    if q.cursor.is_some() {
        return Err(Failure::Stale);
    }
    let actions = chunk
        .iter()
        .map(|&(id, label)| Action {
            section: q.section.clone(),
            label: label.into(),
            target: Some(id.into()),
            ..Default::default()
        })
        .collect();
    Ok(Selection::Menu(Page {
        actions,
        ..Default::default()
    }))
}

// Keep the ordinary regional guest and its ABI entry points intact. Only
// these four registrations opt into the menu. The inner guest owns every
// network request as well as the existing listing IDs and page cursors.
#[derive(Default)]
pub struct Grouped<T, const PRIMARY: usize>(T);

impl<T: Source, const PRIMARY: usize> Source for Grouped<T, PRIMARY> {
    fn manifest(&self) -> SourceManifest {
        self.0.manifest()
    }

    fn listings(&self) -> Vec<Listing> {
        self.0.listings()
    }

    fn filters(&self) -> Vec<FilterDef> {
        self.0.filters()
    }

    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        self.0.get_book_list(id, page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        self.0.search(query, page, filters)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        self.0.get_book_details(key)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        self.0.get_chapters(key, page)
    }

    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        self.0.get_chapter_content(key)
    }
}

impl<S: Site, const VERSION: u32, const PRIMARY: usize> ExtendedSource
    for Grouped<Guest<S, VERSION>, PRIMARY>
{
    fn capabilities(&self) -> Vec<Capability> {
        self.0.capabilities()
    }

    fn preferences(&self) -> Result<preferences::Schema, Failure> {
        self.0.preferences()
    }

    fn content(&self, request: &content::Request) -> Result<content::Page, Failure> {
        self.0.content(request)
    }

    fn resolve(&self, request: &content::Request) -> Result<content::Page, Failure> {
        self.0.resolve(request)
    }

    fn discovery(
        &self,
        request: &omnira_source_sdk::discovery::Request,
    ) -> Result<Response, Failure> {
        use omnira_source_sdk::discovery::Request;
        let Request::Query(query) = request else {
            return schema(S::LISTS, PRIMARY);
        };
        if query.book_url.is_some()
            || query.query.is_some()
            || query.sort.is_some()
            || query.variant.is_some()
            || query.preferred_edition.is_some()
            || !query.include.is_empty()
            || !query.exclude.is_empty()
        {
            return Err(Failure::Unsupported);
        }
        match select(S::LISTS, PRIMARY, query)? {
            Selection::Menu(page) => Ok(Response::Page(page)),
            Selection::List(_) if query.target.is_none() => self.0.discovery(request),
            Selection::List(key) => {
                let mut selected = query.clone();
                selected.section = key.into();
                selected.target = None;
                self.0.discovery(&Request::Query(selected))
            }
        }
    }
}
