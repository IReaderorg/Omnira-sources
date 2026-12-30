// SPDX-License-Identifier: GPL-3.0-or-later
//! Listings stay display-only unless the source has an eligible resolver
//! and the host supports selecting and reviewing it separately.
mod playback;
use europe_video::{Fail, Result, identifier, text};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, Feature, HTTP_V2, PAGINATION, PLAYBACK_INDEX, PLAYBACK_LINKS,
        PREFERENCES, RESOLVE, WRITES,
    },
    content::{Page, Request, Work},
    preferences::Schema,
    protocol::*,
    templates::media::{self, Edition},
};
pub use playback::{Exchange, Offers, PartOffers, Resolver, Selection};
use std::{collections::BTreeSet, marker::PhantomData};

const STEPS: Feature = Feature::new("host.playback_steps", 1);
const ROUTING: Feature = Feature::new("host.extractor_routing", 1);
const SERVICES: Feature = Feature::new("source.playback_services", 1);
const PROVIDERS: Feature = Feature::new("source.playback_providers", 1);
const EXCHANGE_FEATURES: [Feature; 4] = [
    HTTP_V2,
    WRITES,
    Feature::new("host.playback_context", 1),
    Feature::new("host.playback_exchange", 1),
];
pub const MAX_EPISODES: usize = 512;

pub struct Episode {
    pub id: String,
    pub name: String,
    pub season: Option<u32>,
    pub number: Option<u32>,
}

pub enum Entries {
    Film(String),
    Series(Vec<Episode>),
}

pub struct ListingDetails {
    pub details: BookDetails,
    pub entries: Entries,
}

pub trait Catalog {
    const VERSION: u32 = 3;
    const ID: &'static str;
    const NAME: &'static str;
    const LANGUAGE: &'static str;
    const DESCRIPTION: &'static str;
    /// First origin owns the public title links.
    const ORIGINS: &'static [&'static str];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)];
    const FEATURES: &'static [Feature] = &[];
    const RESOLVERS: &'static [Resolver] = &[];
    const ROUTE_EXTRACTORS: bool = false;
    /// Additional negotiated abilities for a selected resolver. Neither a
    /// declaration nor the presence of another resolver authorizes a call.
    const PLAYBACK_FEATURES: &'static [Feature] = &[];
    const STEPPED_RESOLVERS: &'static [&'static str] = &[];
    /// Independent selected-service lookup, never a catalog or player grant.
    const SUBTITLE_SERVICE: Option<fn(&Request, &str) -> Result<Page>> = None;

    /// Invoked only after the provider, work, part and route all match.
    /// Override for mixed offers or multiple cuts. Direct callbacks keep
    /// their original interface and require no new host capability.
    fn resolve_selected(request: &Request, site: &Resolver, item: Selection<'_>) -> Result<Page> {
        item.direct(request, site)
    }

    fn browse(section: &str, page: u32) -> Result<BookPage>;
    fn search(query: &str, page: u32) -> Result<BookPage>;
    fn validate(path: &str) -> Result<()>;
    fn load(path: &str) -> Result<ListingDetails>;

    /// An article can limit resolvers to the exact parts with published links.
    /// None retains the static predicate used by service-backed catalogs.
    fn load_playback(path: &str, _routing: bool) -> Result<(ListingDetails, Option<Offers>)> {
        Self::load(path).map(|listing| (listing, None))
    }

    /// Allow a catalog to bind metadata from this exact load to the final
    /// routed parts without refetching the article or changing legacy offers.
    fn playback_index(
        path: &str,
        routing: bool,
        assemble: impl FnOnce(ListingDetails, Option<Offers>) -> Result<Page>,
    ) -> Result<Page> {
        let (listing, offers) = Self::load_playback(path, routing)?;
        assemble(listing, offers)
    }
}

pub struct Listings<T>(PhantomData<T>);

impl<T> Default for Listings<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<T: Catalog> Source for Listings<T> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: T::ID.into(),
            name: T::NAME.into(),
            lang: T::LANGUAGE.into(),
            version: T::VERSION,
            nsfw: false,
            base_urls: T::ORIGINS.iter().copied().map(String::from).collect(),
            supports_latest: T::SECTIONS.iter().any(|(id, _, _)| *id == "latest"),
            description: T::DESCRIPTION.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        T::SECTIONS
            .iter()
            .map(|&(id, label, _)| Listing {
                id: id.into(),
                label: label.into(),
            })
            .collect()
    }

    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        if !filters.is_empty() {
            return Err(Fail::Unsupported.into());
        }
        let (_, _, section) = T::SECTIONS
            .iter()
            .find(|(key, _, _)| *key == id)
            .ok_or(Fail::Unsupported)?;
        if !(1..=1000).contains(&page) {
            return Err(Fail::InvalidResponse.into());
        }
        T::browse(section, page).map_err(Into::into)
    }

    fn search(
        &self,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        if !filters.is_empty() {
            return Err(Fail::Unsupported.into());
        }
        let query = text(query, 256).ok_or(Fail::InvalidResponse)?;
        if !(1..=1000).contains(&page) {
            return Err(Fail::InvalidResponse.into());
        }
        T::search(query, page).map_err(Into::into)
    }

    fn get_book_details(&self, key: &str) -> std::result::Result<BookDetails, String> {
        let path = key
            .strip_prefix(T::ORIGINS[0])
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(Fail::Permission)?;
        T::validate(path)?;
        let data = T::load(path)?;
        if data.details.key != key {
            return Err(Fail::Stale.into());
        }
        Ok(data.details)
    }

    fn get_chapters(&self, _: &str, _: Option<u32>) -> std::result::Result<ChapterPage, String> {
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> std::result::Result<Vec<ChapterPageContent>, String> {
        Err(Fail::Unsupported.into())
    }
}

impl<T: Catalog> ExtendedSource for Listings<T> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            PAGINATION.required(),
            // The services contract depends on both features. No guest
            // preference can opt into playback or grant another origin.
            PREFERENCES.optional(),
            PLAYBACK_LINKS.optional(),
            SERVICES.optional(),
        ];
        features.extend(T::FEATURES.iter().map(|feature| feature.required()));
        if T::ROUTE_EXTRACTORS {
            features.push(ROUTING.optional());
        }
        if !T::RESOLVERS.is_empty() {
            features.push(PROVIDERS.optional());
            if T::SUBTITLE_SERVICE.is_some() {
                features.push(omnira_source_sdk::content::subtitles::FEATURE.optional());
            }
            features.extend(
                T::PLAYBACK_FEATURES
                    .iter()
                    .map(|feature| feature.optional()),
            );
            if !T::STEPPED_RESOLVERS.is_empty() {
                features.push(STEPS.optional());
            }
            if T::RESOLVERS.iter().any(|site| site.exchange.is_some()) {
                features.extend(EXCHANGE_FEATURES.map(Feature::optional));
            }
        }
        features
    }

    fn preferences(&self) -> Result<Schema> {
        Ok(Schema {
            version: 1,
            items: vec![],
        })
    }

    fn content(&self, request: &Request) -> Result<Page> {
        if request.cursor.is_some() || request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Fail::Unsupported);
        }
        T::validate(&request.work_key)?;
        if !SERVICES.supported() {
            return Err(Fail::Unavailable);
        }
        Ok(Work::playback_catalog(&request.work_key, "mixed", T::NAME).into())
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        let handle = request.playback_links()?;
        if !SERVICES.supported() {
            return Err(Fail::Unavailable);
        }
        let enabled = !T::RESOLVERS.is_empty()
            && PROVIDERS.supported()
            && PLAYBACK_LINKS.supported()
            && PREFERENCES.supported();
        let exchange = enabled
            && T::RESOLVERS.iter().any(|site| site.exchange.is_some())
            && EXCHANGE_FEATURES.into_iter().all(Feature::supported);
        let routes = playback::Routes {
            sites: if enabled { T::RESOLVERS } else { &[] },
            exchange,
            stepped: T::STEPPED_RESOLVERS,
            steps: !T::STEPPED_RESOLVERS.is_empty() && STEPS.supported(),
        };
        if let Some(handle) = handle {
            if !enabled {
                return Err(Fail::Unavailable);
            }
            if handle.starts_with("svc.")
                && let Some(resolve) = T::SUBTITLE_SERVICE
            {
                return resolve(request, handle);
            }
            let approved = omnira_source_sdk::host::settings::get("playback.provider");
            return playback::selected(
                request,
                handle,
                routes,
                approved.as_deref(),
                T::validate,
                T::resolve_selected,
            );
        }
        if request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Fail::Unsupported);
        }
        T::validate(&request.work_key)?;
        let routing = T::ROUTE_EXTRACTORS && ROUTING.supported();
        let assemble = |listing: ListingDetails, offers| {
            if listing.details.key != format!("{}/{}", T::ORIGINS[0], request.work_key) {
                return Err(Fail::Stale);
            }
            let mut result = page(request, T::NAME, listing)?;
            if enabled || routing {
                playback::choices(&mut result.work, routes, offers)?;
            }
            Ok(result)
        };
        if enabled {
            T::playback_index(&request.work_key, routing, assemble)
        } else if routing {
            let (listing, offers) = T::load_playback(&request.work_key, true)?;
            assemble(listing, offers)
        } else {
            assemble(T::load(&request.work_key)?, None)
        }
    }
}

fn page(req: &Request, service: &str, listing: ListingDetails) -> Result<Page> {
    // A site may mix film and series articles under the same slug pattern.
    // The first, offline response cannot infer a type from the title.
    let mut work = Work {
        key: req.work_key.clone(),
        title: service.into(),
        kind: "mixed".into(),
        ..Work::default()
    };
    let episodes = match listing.entries {
        Entries::Film(key) => {
            if req.cursor.is_some() {
                return Err(Fail::Stale);
            }
            if !identifier(&key) || text(&listing.details.title, 512).is_none() {
                return Err(Fail::InvalidResponse);
            }
            work.parts
                .push(Edition::movie().part(&key, &listing.details.title, vec![]));
            return Ok(work.into());
        }
        Entries::Series(rows) if rows.is_empty() => return Err(Fail::Unavailable),
        Entries::Series(rows) => rows,
    };
    if episodes.len() > MAX_EPISODES {
        return Err(Fail::InvalidResponse);
    }
    let mut seen = BTreeSet::new();
    let mut seasons = BTreeSet::new();
    let mut start = 0;
    if let Some(cursor) = req.cursor.as_deref() {
        let (n, last) = cursor.split_once('.').ok_or(Fail::Stale)?;
        start = n.parse::<usize>().map_err(|_| Fail::Stale)?;
        if start == 0 || start >= episodes.len() || last != episodes[start - 1].id {
            return Err(Fail::Stale);
        }
    }
    for (index, entry) in episodes.iter().enumerate() {
        if !identifier(&entry.id) || text(&entry.name, 512).is_none() || !seen.insert(&entry.id) {
            return Err(Fail::InvalidResponse);
        }
        if index < start {
            continue;
        }
        if work.parts.len() == 256
            || (seasons.len() == 128 && entry.season.is_some_and(|n| !seasons.contains(&n)))
        {
            return Ok(Page {
                work,
                next_cursor: Some(format!("{index}.{}", episodes[index - 1].id)),
            });
        }
        let mut part = Edition::series().part(&entry.id, &entry.name, vec![]);
        part.number = entry.number.map(|n| n.to_string());
        if let Some(number) = entry.season {
            let id = format!("season-{number}");
            if seasons.insert(number) {
                work.collections
                    .push(media::season(&id, &number.to_string(), Some(number)));
            }
            part.collection_key = Some(id);
        }
        work.parts.push(part);
    }
    Ok(work.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(count: u32) -> ListingDetails {
        ListingDetails {
            details: BookDetails {
                key: "https://catalog.example/show".into(),
                title: "Show".into(),
                author: None,
                description: None,
                cover_url: None,
                genres: vec![],
                status: None,
            },
            entries: Entries::Series(
                (1..=count)
                    .map(|n| Episode {
                        id: format!("id-{n}"),
                        name: format!("Item {n}"),
                        season: Some(1),
                        number: Some(n),
                    })
                    .collect(),
            ),
        }
    }

    #[test]
    fn display_only_index_is_ordered_and_continuation_is_bound_to_the_previous_row() {
        let mut req = Request {
            work_key: "show".into(),
            ..Request::default()
        };
        let first = page(&req, "Catalog", series(257)).unwrap();
        assert_eq!(first.work.parts.len(), 256);
        assert!(first.work.parts.iter().all(|p| p.segments.is_empty()));
        req.cursor = first.next_cursor;
        let last = page(&req, "Catalog", series(257)).unwrap();
        assert_eq!(last.work.parts.len(), 1);
        assert_eq!(last.work.parts[0].number.as_deref(), Some("257"));
        assert_eq!(last.work.collections[0].number, Some(1));
        assert_eq!(last.work.title, first.work.title);
        assert!(last.next_cursor.is_none());
        let mut changed = series(257);
        if let Entries::Series(episodes) = &mut changed.entries {
            episodes.swap(255, 256);
        }
        assert!(matches!(page(&req, "Catalog", changed), Err(Fail::Stale)));
    }

    #[test]
    fn no_placeholder_or_playable_row_for_hidden_and_oversized_lists() {
        let req = Request::default();
        assert!(matches!(
            page(&req, "Catalog", series(0)),
            Err(Fail::Unavailable)
        ));
        assert!(matches!(
            page(&req, "Catalog", series(513)),
            Err(Fail::InvalidResponse)
        ));
        let mut film = series(0);
        film.entries = Entries::Film("movie".into());
        let movie = page(&req, "Catalog", film).unwrap();
        assert_eq!(movie.work.parts[0].kind, "movie");
        assert!(movie.work.parts[0].segments.is_empty());
    }
}
