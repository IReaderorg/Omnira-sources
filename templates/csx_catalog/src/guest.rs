// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared listing owner binds the provider to one work and part before
//! this site-specific callback can load any article or publish new routes.
use super::{
    Articles, Profile, Resolver, Selection, Site, article, cards, details, hits, playback,
};
use europe_video::{Fail, Result, get};
use omnira_cloud_video::factory::{EXTRACTOR_CHOICES, PLAYBACK_EDITIONS};
use omnira_regional_video::subtitles::{self, Ids};
use omnira_source_sdk::{
    capabilities::{Feature, HTML_ROWS},
    content::{Page, Request},
    protocol::BookPage,
};
use video_listings::{Catalog, ListingDetails, Listings};

pub type Guest<S> = Listings<Articles<S>>;

impl<S: Site> Catalog for Articles<S> {
    const ID: &'static str = S::ID;
    const NAME: &'static str = S::NAME;
    const LANGUAGE: &'static str = S::LANG;
    const DESCRIPTION: &'static str = S::DESCRIPTION;
    const ORIGINS: &'static [&'static str] = S::ORIGINS;
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = S::SECTIONS;
    const FEATURES: &'static [Feature] = &[HTML_ROWS];
    const RESOLVERS: &'static [Resolver] = S::RESOLVERS;
    const ROUTE_EXTRACTORS: bool = !S::RESOLVERS.is_empty();

    const PLAYBACK_FEATURES: &'static [Feature] = &[EXTRACTOR_CHOICES, PLAYBACK_EDITIONS];
    const STEPPED_RESOLVERS: &'static [&'static str] = &[playback::PAGES];
    const SUBTITLE_SERVICE: Option<fn(&Request, &str) -> Result<Page>> =
        if matches!(S::PROFILE, Profile::Vega) {
            Some(|request, handle| subtitles::resolve(Ids::Imdb, request, handle))
        } else {
            None
        };

    fn resolve_selected(request: &Request, site: &Resolver, item: Selection<'_>) -> Result<Page> {
        playback::refresh::<S>(request, site, item)
    }

    fn browse(section: &str, page: u32) -> Result<BookPage> {
        let url = S::PROFILE.browse_url(S::ORIGINS[0], section, page);
        let body = get(&url)?;
        cards(S::PROFILE, S::ORIGINS[0], &body, page)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let root = S::ORIGINS[0];
        let url = S::PROFILE.search_url(root, query, page)?;
        let body = get(&url)?;
        match S::PROFILE {
            Profile::Drive | Profile::Vega => hits(root, &body, page),
            Profile::Mod | Profile::Bolly => cards(S::PROFILE, root, &body, page),
        }
    }

    fn validate(path: &str) -> Result<()> {
        if article(path) {
            Ok(())
        } else {
            Err(Fail::Permission)
        }
    }

    fn load(path: &str) -> Result<ListingDetails> {
        let url = format!("{}/{path}", S::ORIGINS[0]);
        let body = get(&url)?;
        details::load::<S>(&url, &body)
    }

    fn load_playback(
        path: &str,
        routing: bool,
    ) -> Result<(ListingDetails, Option<video_listings::Offers>)> {
        let (listing, offers, _) = playback::index::<S>(path, routing, false)?;
        Ok((listing, offers))
    }

    fn playback_index(
        path: &str,
        routing: bool,
        assemble: impl FnOnce(ListingDetails, Option<video_listings::Offers>) -> Result<Page>,
    ) -> Result<Page> {
        let captions = Self::SUBTITLE_SERVICE.is_some()
            && omnira_source_sdk::content::subtitles::FEATURE.supported();
        let (listing, offers, binding) = playback::index::<S>(path, routing, captions)?;
        let mut page = assemble(listing, offers)?;
        if let Some(binding) = binding {
            subtitles::imdb_parts(&mut page.work, &binding.imdb, &binding.parts)?;
        }
        Ok(page)
    }
}
