// SPDX-License-Identifier: GPL-3.0-or-later
//! Public Aurora listings. A selected video requires a separate host exchange.
mod guest;
mod playback;
mod transport;
use europe_video::{
    Fail, Result, decode, identifier,
    publication::{CATALOG_DATES, ResponseTime, TIME_UTILITY},
    text,
};
use omnira_cloud_video::identity::Seasons;
use omnira_source_sdk::{
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};
use video_listings::{Catalog, Entries, Episode, ListingDetails, MAX_EPISODES, Offers, Resolver};

const SITE: &str = "https://public.aurora.enhanced.live";

pub trait Channel {
    const ID: &'static str;
    const NAME: &'static str;
    const ORIGIN: &'static str;
    const ENVIRONMENT: &'static str;
    const LIBRARY: &'static str;
}

pub struct Aurora<C>(PhantomData<C>);
pub use guest::Guest;

impl<C: Channel> Catalog for Aurora<C> {
    const ID: &'static str = C::ID;
    const NAME: &'static str = C::NAME;
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str =
        "Sendungen und Folgen aus der Mediathek. Ungeschützte Videos erst nach Freigabe abspielen.";
    const ORIGINS: &'static [&'static str] = &[C::ORIGIN, SITE];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] =
        &[("home", "Sendungen", "homepage")];
    const PLAYBACK_FEATURES: &'static [omnira_source_sdk::capabilities::Feature] =
        &[TIME_UTILITY, CATALOG_DATES];
    const RESOLVERS: &'static [Resolver] = &[Resolver {
        key: C::ENVIRONMENT,
        label: C::NAME,
        origin: SITE,
        exchange: Some(playback::EXCHANGE),
        supports: |item| playback::video_id(item).is_some(),
        load: playback::resolve,
    }];

    fn browse(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(end(vec![]));
        }
        let url = format!(
            "{SITE}/site/page/{section}/?filter[environment]={}&v=2&include=default",
            C::ENVIRONMENT
        );
        homepage(C::ORIGIN, C::LIBRARY, &transport::catalog(&url)?)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        // The reference only provides this twenty-item result window.
        if page != 1 {
            return Ok(end(vec![]));
        }
        let url = format!(
            "{SITE}/site/search/page/?q={}&filter[environment]={}&filter[type]=showpage&page[size]=20&v=2&include=default",
            encode_query_component(query),
            C::ENVIRONMENT
        );
        results(C::ORIGIN, C::LIBRARY, &transport::catalog(&url)?)
    }

    fn validate(path: &str) -> Result<()> {
        slug(C::LIBRARY, path).map(|_| ())
    }

    fn load(path: &str) -> Result<ListingDetails> {
        Self::listing(path, false).map(|(listing, _)| listing)
    }

    fn load_playback(path: &str, _routing: bool) -> Result<(ListingDetails, Option<Offers>)> {
        let (listing, blocked) = Self::listing(path, true)?;
        let mut offers = published_offers(&listing.entries, C::ENVIRONMENT);
        if let Some(rows) = &mut offers {
            rows.retain(|key, _| !blocked.contains(key));
        }
        Ok((listing, offers))
    }
}

impl<C: Channel> Aurora<C> {
    fn listing(path: &str, playback: bool) -> Result<(ListingDetails, BTreeSet<String>)> {
        let id = slug(C::LIBRARY, path)?;
        let url = format!(
            "{SITE}/site/page/{id}/?filter[environment]={}&parent_slug={}&v=2",
            C::ENVIRONMENT,
            C::LIBRARY
        );
        let (body, clock) = if playback {
            let (body, time) = transport::timed(&url)?;
            (body, Some(time))
        } else {
            (transport::catalog(&url)?, None)
        };
        scoped_record(&format!("{}/{path}", C::ORIGIN), id, &body, C::NAME, clock)
    }
}

// Retain the original publisher video IDs, including display-only items.
// No ordinal, heading, or list position identifies an exchange target.
fn published_offers(entries: &Entries, site: &'static str) -> Option<Offers> {
    let Entries::Series(rows) = entries else {
        return None;
    };
    let mut by_pair = BTreeMap::new();
    for row in rows {
        let Some(pair) = Seasons::WithSpecials.pair(row.season, row.number) else {
            continue;
        };
        if promotional(Some(&row.name)) || row.name.eq_ignore_ascii_case("sample") {
            continue;
        }
        // Multiple IDs at one coordinate lack a stable cut discriminator.
        by_pair
            .entry(pair)
            .and_modify(|prior| *prior = None)
            .or_insert(Some(&row.id));
    }
    let mut offers = Offers::new();
    for key in by_pair.into_values().flatten() {
        offers
            .entry(key.clone())
            .or_default()
            .providers
            .insert(site);
    }
    Some(offers)
}

#[derive(Deserialize)]
struct Home {
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Search {
    data: Vec<Show>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Show {
    title: String,
    slug: String,
    description: Option<String>,
    meta_description: Option<String>,
    #[serde(default)]
    taxonomies: Vec<Tag>,
    #[serde(default)]
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Tag {
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Block {
    #[serde(rename = "type")]
    block_type: Option<String>,
    show_id: Option<String>,
    video_id: Option<String>,
    title: Option<String>,
    #[serde(default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    #[serde(rename = "type")]
    item_type: Option<String>,
    video_type: Option<String>,
    show: Option<ShowRef>,
    channel: Option<ChannelRef>,
    publish_start: Option<String>,
    publish_end: Option<String>,
    id: Option<String>,
    title: Option<String>,
    page_type: Option<String>,
    link: Option<Link>,
    alternate_id: Option<String>,
    url: Option<String>,
    #[serde(default, deserialize_with = "coordinate")]
    episode_number: Option<u32>,
    #[serde(default, deserialize_with = "coordinate")]
    season_number: Option<u32>,
}

fn coordinate<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> std::result::Result<Option<u32>, D::Error> {
    // A malformed number invalidates its own selection, not sibling seasons.
    let value = serde_json::Value::deserialize(decoder)?;
    Ok(value.as_u64().and_then(|n| u32::try_from(n).ok()))
}

#[derive(Deserialize)]
struct ChannelRef {
    #[serde(default)]
    title: String,
}

fn same_channel(row: &Item, channel: &str) -> bool {
    // A publisher's channel ID isn't a service environment. Compare the
    // declared name only and let the scoped response own untagged rows.
    let Some(source) = &row.channel else {
        return true;
    };
    let normalized = |s: &str| s.split_whitespace().collect::<String>().to_lowercase();
    !source.title.trim().is_empty() && normalized(&source.title) == normalized(channel)
}

#[derive(Deserialize)]
struct ShowRef {
    id: Option<String>,
}

#[derive(Deserialize)]
struct Link {
    url: String,
}

fn slug<'a>(library: &str, path: &'a str) -> Result<&'a str> {
    path.split_once('/')
        .filter(|(group, id)| *group == library && identifier(id))
        .map(|(_, id)| id)
        .ok_or(Fail::Permission)
}

fn home_id<'a>(base: &str, library: &str, item: &'a Item) -> Option<&'a str> {
    if item.page_type.as_deref()? != "showpage" {
        return None;
    }
    if let Some(link) = &item.link {
        let path = link
            .url
            .strip_prefix(base)
            .unwrap_or(&link.url)
            .strip_prefix('/')?;
        return slug(library, path.strip_suffix('/').unwrap_or(path)).ok();
    }
    item.alternate_id
        .as_deref()
        .or(item.url.as_deref())
        .filter(|s| identifier(s))
}

fn end(books: Vec<BookItem>) -> BookPage {
    BookPage {
        books,
        has_next_page: false,
    }
}

fn item(base: &str, library: &str, id: &str, name: &str) -> Option<BookItem> {
    if !identifier(id) {
        return None;
    }
    Some(BookItem {
        key: format!("{base}/{library}/{id}"),
        title: text(name, 512)?.into(),
        author: None,
        // Image service URLs do not confer a guest or cover origin grant.
        cover_url: None,
    })
}

fn homepage(base: &str, library: &str, body: &str) -> Result<BookPage> {
    let home: Home = decode(body)?;
    if home.blocks.len() > 128 {
        return Err(Fail::InvalidResponse);
    }
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    let mut has_shows = false;
    for entry in home.blocks.iter().flat_map(|b| &b.items) {
        has_shows |= entry.page_type.as_deref() == Some("showpage");
        if let Some(id) = home_id(base, library, entry)
            && let Some(row) = entry
                .title
                .as_deref()
                .and_then(|title| item(base, library, id, title))
            && seen.insert(id)
        {
            books.push(row);
            if books.len() > 256 {
                return Err(Fail::InvalidResponse);
            }
        }
    }
    if has_shows && books.is_empty() {
        return Err(Fail::InvalidResponse);
    }
    Ok(end(books))
}

fn results(base: &str, library: &str, body: &str) -> Result<BookPage> {
    let search: Search = decode(body)?;
    if search.data.len() > 20 {
        return Err(Fail::InvalidResponse);
    }
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for show in &search.data {
        if let Some(row) = item(base, library, &show.slug, &show.title)
            && seen.insert(&show.slug)
        {
            books.push(row);
        }
    }
    if !search.data.is_empty() && books.is_empty() {
        return Err(Fail::InvalidResponse);
    }
    Ok(end(books))
}

fn promotional(kind: Option<&str>) -> bool {
    kind.is_some_and(|value| {
        value
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|component| {
                matches!(
                    component.to_ascii_lowercase().as_str(),
                    "trailer"
                        | "teaser"
                        | "preview"
                        | "clip"
                        | "promo"
                        | "related"
                        | "recommendations"
                )
            })
    })
}

fn episodes(
    blocks: &[Block],
    owner: &str,
    channel: &str,
    clock: Option<ResponseTime>,
    blocked: &mut BTreeSet<String>,
) -> Result<Vec<Episode>> {
    let mut ids = BTreeMap::new();
    let mut entries = Vec::new();
    let mut windows = Vec::new();
    let mut inspected = 0usize;
    for block in blocks.iter().filter(|block| {
        block.show_id.as_deref().is_none_or(|id| id == owner)
            && !promotional(block.block_type.as_deref())
    }) {
        inspected = inspected.saturating_add(block.items.len());
        if inspected > 2048 {
            return Err(Fail::InvalidResponse);
        }
        for episode in &block.items {
            // Subsequent unlabelled blocks may contain related shows.
            // Accept only children with their own matching show reference.
            if block.show_id.is_none() && episode.show.is_none()
                || episode
                    .show
                    .as_ref()
                    .is_some_and(|show| show.id.as_deref() != Some(owner))
                || !same_channel(episode, channel)
                || episode.page_type.as_deref() == Some("showpage")
                || promotional(episode.video_type.as_deref())
                || promotional(episode.item_type.as_deref())
                || promotional(episode.page_type.as_deref())
            {
                continue;
            }
            let Some(id) = episode.id.as_deref() else {
                continue;
            };
            if !identifier(id) {
                return Err(Fail::InvalidResponse);
            }
            windows.push((
                id,
                (
                    episode.publish_start.as_deref(),
                    episode.publish_end.as_deref(),
                ),
            ));
            let pair = (episode.season_number, episode.episode_number);
            if let Some(prior) = ids.insert(id, pair) {
                if prior != pair {
                    return Err(Fail::Stale);
                }
                continue;
            }
            let name = match episode.title.as_deref().and_then(|s| text(s, 512)) {
                Some(value) => value.to_owned(),
                None => match episode.episode_number {
                    Some(no) => format!("Folge {no}"),
                    None => continue,
                },
            };
            entries.push(Episode {
                id: format!("episode-{id}"),
                name,
                season: episode.season_number,
                number: episode.episode_number,
            });
            if entries.len() > MAX_EPISODES {
                return Err(Fail::InvalidResponse);
            }
        }
    }
    if let Some(time) = clock {
        let dates: Vec<_> = windows.iter().map(|(_, bounds)| *bounds).collect();
        let available = time.windows(&dates).unwrap_or_else(|_| {
            dates
                .iter()
                .map(|&(start, end)| start.is_none() && end.is_none())
                .collect()
        });
        for ((id, _), available) in windows.into_iter().zip(available) {
            if !available {
                blocked.insert(format!("episode-{id}"));
            }
        }
    }
    Ok(entries)
}

#[cfg(test)]
fn record(key: &str, expected: &str, body: &str) -> Result<ListingDetails> {
    scoped_record(key, expected, body, "Dmax", None).map(|(listing, _)| listing)
}

fn scoped_record(
    key: &str,
    expected: &str,
    body: &str,
    channel: &str,
    clock: Option<ResponseTime>,
) -> Result<(ListingDetails, BTreeSet<String>)> {
    let show: Show = decode(body)?;
    if show.slug != expected {
        return Err(Fail::Stale);
    }
    if show.blocks.len() > 128 {
        return Err(Fail::InvalidResponse);
    }
    let name = text(&show.title, 512).ok_or(Fail::InvalidResponse)?;
    let description = show
        .description
        .as_deref()
        .and_then(|s| text(s, 8192))
        .or_else(|| show.meta_description.as_deref().and_then(|s| text(s, 8192)))
        .map(str::to_owned);
    // Dmax.load uses the primary show identity. More season blocks may
    // contribute only when the exact same show ID is repeated.
    let mut blocked = BTreeSet::new();
    let owner = show
        .blocks
        .iter()
        .filter(|block| !promotional(block.block_type.as_deref()))
        .find_map(|block| block.show_id.as_deref());
    let entries = if let Some(owner) = owner {
        if !identifier(owner) {
            return Err(Fail::InvalidResponse);
        }
        Entries::Series(episodes(&show.blocks, owner, channel, clock, &mut blocked)?)
    } else {
        let mut videos = show
            .blocks
            .iter()
            .filter(|b| {
                b.title.as_deref() == Some(&show.title) && !promotional(b.block_type.as_deref())
            })
            .filter_map(|b| b.video_id.as_deref().filter(|id| identifier(id)));
        match videos.next() {
            Some(id) if videos.any(|other| other != id) => return Err(Fail::Stale),
            Some(id) => Entries::Film(format!("film-{id}")),
            // Upcoming titles retain details without a playable part.
            None => Entries::Series(vec![]),
        }
    };
    let mut genres = Vec::new();
    for tag in show.taxonomies.iter().take(24) {
        if let Some(name) = text(&tag.title, 96)
            && !genres.iter().any(|s| s == name)
        {
            genres.push(name.to_owned());
        }
    }
    Ok((
        ListingDetails {
            details: BookDetails {
                key: key.into(),
                title: name.into(),
                author: None,
                description,
                genres,
                status: None,
                cover_url: None,
            },
            entries,
        },
        blocked,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_homepage_honors_showpage_and_preserves_first_link_order() {
        let data = r#"{"blocks":[{"items":[
            {"pageType":"clip","title":"Trailer","alternateId":"ignore"},
            {"pageType":"showpage","title":"First","link":{"url":"/sendungen/first/"}},
            {"pageType":"showpage","title":"Duplicate","alternateId":"first"},
            {"pageType":"showpage","title":"Foreign","link":{"url":"https://other.example/sendungen/foreign"}}]},
            {"items":[{"pageType":"showpage","title":"Next","url":"second"}]}]}"#;
        let page = homepage("https://shows.example", "sendungen", data).unwrap();
        assert_eq!(
            page.books.iter().map(|v| &*v.title).collect::<Vec<_>>(),
            ["First", "Next"]
        );
        assert_eq!(page.books[0].key, "https://shows.example/sendungen/first");
        assert!(!page.has_next_page);
    }

    #[test]
    fn scoped_search_uses_the_service_owning_the_selected_slug() {
        let result = results(
            "https://shows.example",
            "mediathek",
            r#"{"data":[{"title":"Show","slug":"public"}]}"#,
        )
        .unwrap();
        assert_eq!(
            result.books[0].key,
            "https://shows.example/mediathek/public"
        );
        assert!(slug("mediathek", "sendungen/public").is_err());
        assert!(slug("mediathek", "mediathek/../other").is_err());
        assert!(slug("mediathek", "mediathek/public?more").is_err());
    }

    #[test]
    fn only_distinct_stable_ids_from_the_selected_show_are_indexed() {
        let details = record(
            "https://shows.example/sendungen/test",
            "test",
            r#"{
            "title":"Show","slug":"test","blocks":[
                {"showId":"alpha","items":[
                    {"id":"part-a","seasonNumber":1,"episodeNumber":2,"title":"Two"},
                    {"title":"Unpublished"},
                    {"id":"part-a","seasonNumber":1,"episodeNumber":2,"title":"Two"}]},
                {"showId":"other","items":[{"id":"part-b","title":"Related show"}]}
            ]}"#,
        )
        .unwrap();
        let Entries::Series(rows) = details.entries else {
            panic!()
        };
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "episode-part-a");
        assert_eq!(rows[0].name, "Two");
        assert_eq!(rows[0].season, Some(1));
        assert_eq!(rows[0].number, Some(2));
    }

    #[test]
    fn changed_slug_or_reassigned_episode_is_not_silently_joined() {
        assert!(matches!(
            record(
                "https://shows.example/sendungen/test",
                "test",
                r#"{"title":"Other","slug":"other","blocks":[]}"#
            ),
            Err(Fail::Stale)
        ));
        assert!(matches!(
            record(
                "https://shows.example/sendungen/test",
                "test",
                r#"{"title":"Show","slug":"test","blocks":[{"showId":"alpha","items":[{"id":"abc","episodeNumber":1},{"id":"abc","episodeNumber":2}]}]}"#
            ),
            Err(Fail::Stale)
        ));
    }
}

#[cfg(test)]
mod episode_cases {
    use super::*;

    #[test]
    fn scoped_season_blocks_keep_publisher_ids_and_fail_closed_for_undated_hosts() {
        let body = r#"{"slug":"river","title":"River","blocks":[
            {"type":"related","showId":"other","items":[{"id":"75001","seasonNumber":1,"episodeNumber":1}]},
            {"showId":"river","items":[
                {"id":"75002","channel":{"title":"Tele 5"},"seasonNumber":1,"episodeNumber":2},
                {"id":"75003","channel":{"title":"DMAX"},"seasonNumber":1,"episodeNumber":3},
                {"id":"75004","seasonNumber":1,"episodeNumber":4,"publishEnd":"2025-01-01T00:00:00Z"},
                {"id":"75005","seasonNumber":1,"episodeNumber":-1,"title":"Unknown"}
            ]},
            {"items":[
                {"id":"75006","show":{"id":"river"},"seasonNumber":2,"episodeNumber":2},
                {"id":"75007","show":{"id":"other"},"seasonNumber":2,"episodeNumber":3},
                {"id":"75008","seasonNumber":2,"episodeNumber":4}
            ]}
        ]}"#;
        let (listing, denied) = scoped_record(
            "https://shows.example/mediathek/river",
            "river",
            body,
            "Tele5",
            Some(ResponseTime::default()),
        )
        .unwrap();
        assert!(denied.contains("episode-75004"));
        let mut options = published_offers(&listing.entries, "tele5").unwrap();
        options.retain(|key, _| !denied.contains(key));
        assert_eq!(
            options.keys().map(String::as_str).collect::<Vec<_>>(),
            ["episode-75002", "episode-75006"]
        );
        assert!(
            options
                .values()
                .all(|item| item.providers.contains("tele5"))
        );
    }

    #[test]
    fn same_show_seasons_retain_explicit_zero_and_exclude_promotions() {
        let listing = record(
            "https://tv.example/sendungen/field",
            "field",
            r#"{
            "title":"Field","slug":"field","blocks":[
                {"showId":"primary","items":[
                    {"id":"101","title":"Special","seasonNumber":0,"episodeNumber":1},
                    {"id":"102","title":"Promo","videoType":"TRAILER"},
                    {"id":"103","title":"Other","show":{"id":"foreign"}}]},
                {"showId":"primary","items":[
                    {"id":"104","seasonNumber":1,"episodeNumber":2,"show":{"id":"primary"}}]},
                {"showId":"foreign","items":[{"id":"105","title":"Other"}]}
            ]}"#,
        )
        .unwrap();
        let Entries::Series(rows) = listing.entries else {
            panic!("series expected")
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].season, Some(0));
        assert_eq!(rows[1].id, "episode-104");
        assert_eq!(rows[1].number, Some(2));
    }

    #[test]
    fn only_unique_published_coordinates_offer_a_series_exchange() {
        let listing = record(
            "https://tv.example/show/field",
            "field",
            r#"{
            "title":"Field","slug":"field","blocks":[{"showId":"primary","items":[
                {"id":"101","seasonNumber":0,"episodeNumber":1},
                {"id":"102","seasonNumber":1,"episodeNumber":1},
                {"id":"103","seasonNumber":0,"title":"Unnumbered"},
                {"id":"104","episodeNumber":1},
                {"id":"105","seasonNumber":0,"episodeNumber":2},
                {"id":"106","seasonNumber":0,"episodeNumber":2},
                {"id":"107","seasonNumber":0,"episodeNumber":0},
                {"id":"108","seasonNumber":0,"episodeNumber":3,"title":"Trailer"}
            ]}]}"#,
        )
        .unwrap();
        let offered = published_offers(&listing.entries, "channel").unwrap();
        assert_eq!(
            offered.keys().map(String::as_str).collect::<Vec<_>>(),
            ["episode-101", "episode-102"]
        );
        assert!(offered["episode-101"].providers.contains("channel"));
        assert!(published_offers(&Entries::Film("film-101".into()), "channel").is_none());
    }

    #[test]
    fn conflicting_film_blocks_and_reassigned_rows_are_stale() {
        for body in [
            r#"{"title":"Field","slug":"field","blocks":[
                {"title":"Field","videoId":"101"},{"title":"Field","videoId":"102"}]}"#,
            r#"{"title":"Field","slug":"field","blocks":[
                {"showId":"primary","items":[{"id":"101","episodeNumber":1}]},
                {"showId":"primary","items":[{"id":"101","episodeNumber":2}]}]}"#,
        ] {
            assert!(matches!(
                record("https://tv.example/show/field", "field", body),
                Err(Fail::Stale)
            ));
        }
    }
}
