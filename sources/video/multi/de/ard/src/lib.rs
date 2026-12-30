// SPDX-License-Identifier: GPL-3.0-or-later
//! ARD Mediathek — anonymous on-demand pages. No live feed, sign-in,
// age-gate workaround or synthetic client headers.
use europe_video::{
    BroadcastFiles, Fail, Programme, Result, Service, Video, decode, get_projected, https,
    identifier, language, media_format, text, video,
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::{
        media::{Edition, subtitle},
        playback::Links,
    },
};
use serde::{
    Deserialize,
    de::{Deserializer, IgnoredAny, SeqAccess, Visitor},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const API: &str = "https://api.ardmediathek.de";
const BASE: &str = "page-gateway/pages/ard/";
const COVER: &str = "https://api.ardmediathek.de/";
const PICTURES: &str = "https://www.ardmediathek.de/";
struct Ard;
type Guest = Video<Ard>;
omnira_source_sdk::export_extended_source!(Guest);

#[derive(Deserialize)]
struct Target {
    id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}
#[derive(Deserialize)]
struct TargetLinks {
    target: Option<Target>,
}
#[derive(Deserialize)]
struct Image {
    src: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Teaser {
    id: Option<String>,
    links: Option<TargetLinks>,
    core_asset_type: Option<String>,
    title: Option<String>,
    short_title: Option<String>,
    available_from: Option<String>,
    available_to: Option<String>,
    #[serde(skip)]
    unavailable: bool,
    images: Option<BTreeMap<String, Image>>,
}

fn id_ok(id: &str) -> bool {
    identifier(id) && !id.contains('.')
}

fn series(kind: &str) -> bool {
    kind.ends_with("SERIES") || kind == "SINGLE"
}

impl Teaser {
    fn item(&self) -> Option<(&str, &str)> {
        let target = self.links.as_ref().and_then(|l| l.target.as_ref());
        if target
            .and_then(|v| v.kind.as_deref())
            .is_some_and(|s| s.ends_with("external"))
            || self
                .core_asset_type
                .as_deref()
                .is_some_and(|s| s.ends_with("LIVESTREAM") || s.ends_with("TRAILER"))
        {
            return None;
        }
        let id = target
            .and_then(|t| t.id.as_deref())
            .or(self.id.as_deref())
            .filter(|id| id_ok(id))?;
        let title = self
            .title
            .as_deref()
            .and_then(|s| text(s, 256))
            .or_else(|| self.short_title.as_deref().and_then(|s| text(s, 256)))?;
        Some((id, title))
    }
}

fn picture(image: &Image) -> Option<String> {
    let raw = image.src.as_deref()?;
    if !(raw.starts_with(COVER) || raw.starts_with(PICTURES)) {
        return None;
    }
    // Only the recognized public resize template has a canonical image
    // resource. Catalog covers must be queryless. Unknown parameters,
    // including signed URLs, always invalidate the whole candidate.
    if let Some((path, query)) = raw.split_once('?') {
        let id = path.strip_prefix("https://api.ardmediathek.de/image-service/images/")?;
        let revision = query.strip_prefix("w={width}&ch=")?;
        if id.is_empty()
            || id.contains(['/', '{', '}'])
            || revision.len() != 16
            || !revision.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        return https(path).map(str::to_owned);
    }
    let url = raw.replace("{width}", "480");
    https(&url)?;
    Some(url)
}

const PAGE_SIZE: usize = 128;
const ASSET_PAGE: usize = 200;
const MAX_ROWS: usize = 500;
// The grouping document consumes the first of four resolver requests.
const ASSET_REQUESTS: usize = 3;
// Projection v1 allows 16 paths. A details request needs no episode
// arrays. A season request needs no long synopsis or editorial artwork.
const DETAIL_FIELDS: &[&str] = &[
    "id",
    "title",
    "coreAssetType",
    "synopsis",
    "publicationService.name",
    "publicationService.publisherType",
    "heroImage.src",
    "image.src",
];
const GROUP_FIELDS: &[&str] = &[
    "id",
    "title",
    "coreAssetType",
    "widgets.id",
    "widgets.compilationType",
    "widgets.seasonNumber",
    "widgets.pagination",
    "widgets.teasers.id",
    "widgets.teasers.links.target.id",
    "widgets.teasers.links.target.type",
    "widgets.teasers.coreAssetType",
    "widgets.teasers.title",
    "widgets.teasers.shortTitle",
    "widgets.teasers.availableFrom",
    "widgets.teasers.availableTo",
];
// Search and the final player lookup have different payloads. Never
// materialize an unrelated recommendation rail as part of a selected item.
const SEARCH_FIELDS: &[&str] = &[
    "teasers.id",
    "teasers.links.target.id",
    "teasers.links.target.type",
    "teasers.coreAssetType",
    "teasers.title",
    "teasers.shortTitle",
    "teasers.images.*.src",
];
const PLAYER_FIELDS: &[&str] = &[
    "id",
    "title",
    "coreAssetType",
    "widgets.id",
    "widgets.type",
    "widgets.title",
    "widgets.embeddable",
    "widgets.geoblocked",
    "widgets.isGeoBlocked",
    "widgets.blockedByFsk",
    "widgets.blockedByLoginOnly",
    "widgets.availableFrom",
    "widgets.availableTo",
    "widgets.drm",
    "widgets.requiresSubscription",
    "widgets.mediaCollection",
];
const ASSET_FIELDS: &[&str] = &[
    "id",
    "compilationType",
    "seasonNumber",
    "pagination",
    "teasers.id",
    "teasers.links.target.id",
    "teasers.links.target.type",
    "teasers.coreAssetType",
    "teasers.title",
    "teasers.shortTitle",
    "teasers.availableFrom",
    "teasers.availableTo",
];

#[derive(Default)]
struct Listing {
    seen: BTreeSet<String>,
    books: Vec<BookItem>,
}

impl Listing {
    fn extend(&mut self, rows: &[Teaser]) {
        let remaining = PAGE_SIZE - self.books.len();
        self.books.extend(
            rows.iter()
                .filter_map(|t| {
                    let (id, title) = t.item()?;
                    let kind = t.core_asset_type.as_deref()?;
                    let bucket = if series(kind) { "grouping" } else { "item" };
                    let key = format!("{API}/{BASE}{bucket}/{id}");
                    if !self.seen.insert(key.clone()) {
                        return None;
                    }
                    Some(BookItem {
                        key,
                        title: title.into(),
                        cover_url: t.images.as_ref().and_then(|i| i.values().find_map(picture)),
                        author: None,
                    })
                })
                .take(remaining),
        );
    }

    fn page(self) -> BookPage {
        BookPage {
            books: self.books,
            has_next_page: false,
        }
    }

    fn search_page(mut self, encoded: &str) -> BookPage {
        // ARD ranks shows and videos separately. A dated episode can be the
        // best hit even when its title includes an extra broadcast time.
        let query = encoded.to_ascii_lowercase();
        let words: BTreeSet<_> = query.split("%20").filter(|s| !s.is_empty()).collect();
        self.books.sort_by_cached_key(|book| {
            let title = encode_query_component(&book.title).to_ascii_lowercase();
            if title == query {
                return 0;
            }
            let tokens: BTreeSet<_> = title.split("%20").collect();
            if words.is_subset(&tokens) { 1 } else { 2 }
        });
        self.page()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    page_number: Option<usize>,
    page_size: Option<usize>,
    total_elements: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Publisher {
    name: Option<String>,
    publisher_type: Option<String>,
}

fn tags(rating: Option<&str>, publisher: Option<&Publisher>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    [
        rating.filter(|s| *s != "NONE"),
        publisher.and_then(|p| p.name.as_deref()),
        publisher.and_then(|p| p.publisher_type.as_deref()),
    ]
    .into_iter()
    .flatten()
    .filter_map(|s| text(s, 96))
    .filter(|s| seen.insert(*s))
    .map(str::to_owned)
    .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Widget {
    id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    compilation_type: Option<String>,
    season_number: Option<Value>,
    pagination: Option<Pagination>,
    #[serde(default)]
    teasers: Vec<Teaser>,
    image: Option<Image>,
    images: Option<BTreeMap<String, Image>>,
    synopsis: Option<String>,
    blocked_by_fsk: Option<bool>,
    blocked_by_login_only: Option<bool>,
    geoblocked: Option<bool>,
    is_geo_blocked: Option<bool>,
    drm: Option<bool>,
    requires_subscription: Option<bool>,
    embeddable: Option<bool>,
    media_collection: Option<Value>,
    publication_service: Option<Publisher>,
    maturity_content_rating: Option<String>,
    available_from: Option<String>,
    available_to: Option<String>,
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    id: Option<String>,
    title: String,
    core_asset_type: Option<String>,
    #[serde(default)]
    widgets: Vec<Widget>,
    synopsis: Option<String>,
    hero_image: Option<Image>,
    publication_service: Option<Publisher>,
    #[serde(skip)]
    selected_widget: Option<usize>,
    #[serde(skip)]
    deadline: Option<u64>,
    image: Option<Image>,
}

#[derive(Deserialize)]
struct Front {
    #[serde(deserialize_with = "rails")]
    widgets: BookPage,
}

// A listing needs none of the player or season payloads. Keep only one
// rail at a time, and validate the JSON tail without building more cards.
fn rails<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<BookPage, D::Error> {
    #[derive(Deserialize)]
    struct Rail {
        #[serde(default)]
        teasers: Option<Vec<Teaser>>,
    }
    struct Rails;
    impl<'de> Visitor<'de> for Rails {
        type Value = BookPage;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a list of widgets")
        }

        fn visit_seq<A: SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<BookPage, A::Error> {
            let mut listing = Listing::default();
            while listing.books.len() < PAGE_SIZE {
                let Some(rail) = seq.next_element::<Rail>()? else {
                    return Ok(listing.page());
                };
                if let Some(teasers) = rail.teasers {
                    listing.extend(&teasers);
                }
            }
            while seq.next_element::<IgnoredAny>()?.is_some() {}
            Ok(listing.page())
        }
    }
    d.deserialize_seq(Rails)
}

fn front(body: &str) -> Result<BookPage> {
    Ok(decode::<Front>(body)?.widgets)
}

fn parse(path: &str) -> Result<(&str, &str)> {
    let (bucket, id) = path
        .strip_prefix(BASE)
        .and_then(|p| p.split_once('/'))
        .ok_or(Fail::Permission)?;
    if !matches!(bucket, "grouping" | "item") || !id_ok(id) {
        return Err(Fail::Permission);
    }
    Ok((bucket, id))
}

fn item_player(data: &Document, id: &str) -> Result<Option<usize>> {
    // A page can also contain recommendations and live players. A unique
    // on-demand ID wins regardless of position. Never retry another widget
    // when the matching player denies access.
    let mut selected = None;
    let mut unnamed = None;
    let mut players = 0;
    for (index, widget) in data.widgets.iter().enumerate() {
        if !widget
            .kind
            .as_deref()
            .is_some_and(|kind| kind.starts_with("player"))
        {
            continue;
        }
        players += 1;
        if widget.kind.as_deref() != Some("player_ondemand") {
            continue;
        }
        match widget.id.as_deref() {
            Some(value) if value == id && selected.is_some() => return Err(Fail::Stale),
            Some(value) if value == id => selected = Some(index),
            None => unnamed = Some(index),
            _ => {}
        }
    }
    if let Some(index) = selected {
        if data.id.as_deref().is_some_and(|page| page != id)
            && data.widgets[index].embeddable != Some(true)
        {
            return Err(Fail::Permission);
        }
        return Ok(Some(index));
    }
    if data.id.as_deref() != Some(id) {
        return Err(Fail::Stale);
    }
    // A legacy player can explicitly prohibit embedding. It never
    // supplies a playable alternative to the selected on-demand widget.
    if players == 1
        && data.widgets.iter().any(|w| {
            w.kind.as_deref() == Some("player")
                && w.embeddable == Some(false)
                && w.id.as_deref().is_none_or(|value| value == id)
        })
    {
        return Err(Fail::Permission);
    }
    match players {
        0 => Ok(None),
        1 if unnamed.is_some() => Ok(unnamed),
        _ => Err(Fail::Stale),
    }
}

fn document(bucket: &str, id: &str, body: &str) -> Result<Document> {
    let mut data: Document = decode(body)?;
    if bucket == "item" {
        data.selected_widget = item_player(&data, id)?;
    } else if data.id.as_deref().is_some_and(|n| n != id) {
        return Err(Fail::Stale);
    }
    if data
        .core_asset_type
        .as_deref()
        .is_some_and(|s| s.ends_with("LIVESTREAM") || s.ends_with("TRAILER"))
    {
        return Err(Fail::Unsupported);
    }
    Ok(data)
}

fn load(path: &str, details: bool) -> Result<Document> {
    let (bucket, id) = parse(path)?;
    if bucket == "grouping" {
        let (body, clock) = europe_video::get_timed_projected(
            &format!("{API}/{path}?seasoned=true&embedded=true"),
            if details { DETAIL_FIELDS } else { GROUP_FIELDS },
        )?;
        let mut data = document(bucket, id, &body)?;
        for widget in &mut data.widgets {
            widget.limit_teasers(clock)?;
        }
        return Ok(data);
    }
    let url = format!("{API}/{path}?embedded=true&mcV6=true");
    let (body, clock) = if details {
        europe_video::get_timed(&url)?
    } else {
        europe_video::get_timed_projected(&url, PLAYER_FIELDS)?
    };
    let mut data = document(bucket, id, &body)?;
    data.deadline = available_until(player(&data)?, clock)?;
    Ok(data)
}

fn available_until(
    widget: &Widget,
    clock: europe_video::publication::ResponseTime,
) -> Result<Option<u64>> {
    let page = clock.window(
        widget.available_from.as_deref(),
        widget.available_to.as_deref(),
    )?;
    let Some(collection) = widget.media_collection.as_ref() else {
        return Ok(page);
    };
    let meta = &collection["embedded"]["meta"];
    let date = |key: &str| match &meta[key] {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.as_str())),
        _ => Err(Fail::InvalidResponse),
    };
    let file = clock.window(date("availableFromDateTime")?, date("availableToDateTime")?)?;
    Ok(page.into_iter().chain(file).min())
}

impl Widget {
    fn limit_teasers(&mut self, clock: europe_video::publication::ResponseTime) -> Result<()> {
        if self
            .teasers
            .iter()
            .all(|t| t.available_from.is_none() && t.available_to.is_none())
        {
            return Ok(());
        }
        let dates: Vec<_> = self
            .teasers
            .iter()
            .map(|t| (t.available_from.as_deref(), t.available_to.as_deref()))
            .collect();
        let allowed = clock.windows(&dates)?;
        // Preserve the source array for page counts and stale-boundary checks.
        for (teaser, ok) in self.teasers.iter_mut().zip(allowed) {
            teaser.unavailable = !ok;
        }
        Ok(())
    }

    fn total(&self) -> usize {
        self.pagination
            .as_ref()
            .map_or(self.teasers.len(), |p| p.total_elements)
    }

    fn season(&self) -> Option<u32> {
        self.season_number
            .as_ref()
            .and_then(|n| {
                n.as_str()
                    .and_then(|s| s.parse().ok())
                    .or_else(|| n.as_u64().and_then(|s| u32::try_from(s).ok()))
            })
            .filter(|n| *n > 0)
    }
}

fn windows(groups: &[Widget]) -> Result<Vec<usize>> {
    if groups.len() > MAX_ROWS {
        return Err(Fail::Unavailable);
    }
    let mut limits: Vec<_> = groups.iter().map(Widget::total).collect();
    // A rolling, over-cap show can supply two whole ARD pages. Do not
    // fetch an extra page just to discard half of it.
    if let [size] = limits.as_mut_slice()
        && *size > MAX_ROWS
    {
        *size = 2 * ASSET_PAGE;
    }
    // Keep short seasons intact and share the remaining slots among the
    // longer ones. Presentation order still comes from the grouping.
    let mut order: Vec<_> = (0..groups.len()).collect();
    order.sort_unstable_by_key(|&i| (limits[i], i));
    let mut room = MAX_ROWS;
    for (n, i) in order.into_iter().enumerate() {
        limits[i] = limits[i].min(room / (groups.len() - n));
        room -= limits[i];
    }
    let pages: usize = groups
        .iter()
        .zip(&limits)
        .filter(|(w, limit)| **limit > w.teasers.len())
        .map(|(_, limit)| limit.div_ceil(ASSET_PAGE))
        .sum();
    if pages > ASSET_REQUESTS {
        // Use the first embedded window of each season, reserving scarce
        // requests for seasons with no embedded entries at all.
        let mut available = ASSET_REQUESTS;
        for (w, limit) in groups.iter().zip(&mut limits) {
            if !w.teasers.is_empty() {
                *limit = (*limit).min(w.teasers.len());
            } else if available > 0 {
                *limit = (*limit).min(ASSET_PAGE);
                available -= 1;
            } else {
                *limit = 0;
            }
        }
    }
    Ok(limits)
}

fn season_rows(
    mut widget: Widget,
    limit: usize,
    remaining: &mut usize,
    fetch: &mut impl FnMut(&str) -> Result<Widget>,
) -> Result<Vec<Teaser>> {
    let count = widget.total();
    if limit <= widget.teasers.len() || *remaining == 0 {
        widget.teasers.truncate(limit);
        return Ok(widget.teasers);
    }
    let key = widget
        .id
        .as_deref()
        .filter(|id| id_ok(id))
        .ok_or(Fail::InvalidResponse)?;
    let mut n = 0;
    let mut rows: Vec<Teaser> = Vec::new();
    while rows.len() < limit {
        // The asset service may impose a smaller page size. Keep already
        // verified targets when we reach the request cap. A changed or
        // malformed page still fails the whole navigation as stale.
        if *remaining == 0 {
            break;
        }
        *remaining -= 1;
        let url = format!(
            "{API}/page-gateway/widgets/ard/asset/{key}?pageNumber={n}&pageSize={ASSET_PAGE}&embedded=true"
        );
        let response = fetch(&url)?;
        if response.id.as_deref() != Some(key)
            || response.compilation_type.is_some()
                && response.compilation_type != widget.compilation_type
            || response.season_number.is_some() && response.season() != widget.season()
            || response.pagination.as_ref().is_none_or(|p| {
                p.total_elements != count
                    || p.page_number.is_some_and(|index| index != n)
                    || p.page_size.is_some_and(|size| {
                        size == 0
                            || size > ASSET_PAGE
                            || n * size != rows.len()
                            || response.teasers.len() != size.min(count - rows.len())
                    })
            })
            || response.teasers.is_empty()
            || response.teasers.len() > ASSET_PAGE
            || response.teasers.len() > count - rows.len()
        {
            return Err(Fail::Stale);
        }
        if n == 0
            && widget
                .teasers
                .iter()
                .zip(&response.teasers)
                .any(|(old, new)| old.item().map(|v| v.0) != new.item().map(|v| v.0))
        {
            return Err(Fail::Stale);
        }
        if n > 0
            && let Some((first, _)) = response.teasers.first().and_then(Teaser::item)
            && rows
                .iter()
                .any(|t| t.item().is_some_and(|(id, _)| id == first))
        {
            return Err(Fail::Stale);
        }
        // An embedded restriction must survive a page-zero reload even
        // if the full season endpoint omitted its availability field.
        let mut teasers = response.teasers;
        if n == 0 {
            for (teaser, old) in teasers.iter_mut().zip(&widget.teasers) {
                teaser.unavailable |= old.unavailable;
            }
        }
        rows.extend(teasers);
        n += 1;
    }
    rows.truncate(limit);
    Ok(rows)
}

fn seasons(
    data: Document,
    mut fetch: impl FnMut(&str) -> Result<Widget>,
) -> Result<Vec<Programme>> {
    let mut rows = vec![];
    let mut budget = ASSET_REQUESTS;
    let mut seen = BTreeMap::new();
    let mut groups = vec![];
    for widget in data.widgets {
        if !widget
            .compilation_type
            .as_deref()
            .is_some_and(|s| s.starts_with("itemsOf"))
        {
            continue;
        }
        if widget.total() < widget.teasers.len()
            || widget
                .pagination
                .as_ref()
                .is_some_and(|p| p.page_number.unwrap_or(0) != 0)
        {
            return Err(Fail::Stale);
        }
        if widget.total() != 0 {
            groups.push(widget);
        }
    }
    let limits = windows(&groups)?;
    for (widget, limit) in groups.into_iter().zip(limits) {
        let season = widget.season();
        let numbered =
            season.is_some() && widget.compilation_type.as_deref() == Some("itemsOfSeason");
        for (ordinal, teaser) in season_rows(widget, limit, &mut budget, &mut fetch)?
            .into_iter()
            .enumerate()
        {
            let Some((id, title)) = teaser.item() else {
                continue;
            };
            if teaser.unavailable || teaser.core_asset_type.as_deref().is_some_and(series) {
                continue;
            }
            if let Some(previous) = seen.insert(id.to_owned(), season) {
                if previous.is_some() && season.is_some() && previous != season {
                    return Err(Fail::Stale);
                }
                continue;
            }
            let mut row = Programme::single(id, title);
            row.season = season;
            // Match ARD's numbered season display. Only the teaser target
            // ID is a lookup key. Rolling shows never receive ordinals.
            row.number = numbered.then_some(ordinal as u32 + 1);
            rows.push(row);
        }
    }
    Ok(rows)
}

fn player(data: &Document) -> Result<&Widget> {
    let widget = data
        .selected_widget
        .and_then(|index| data.widgets.get(index))
        .ok_or(Fail::Unavailable)?;
    if let Some(collection) = widget.media_collection.as_ref() {
        let embedded = &collection["embedded"];
        for layer in [collection, embedded, &embedded["meta"]] {
            if layer["isGeoBlocked"] == true {
                return Err(Fail::Region);
            }
            if protected(layer) {
                return Err(Fail::Permission);
            }
        }
    }
    if widget.geoblocked == Some(true) || widget.is_geo_blocked == Some(true) {
        return Err(Fail::Region);
    }
    if widget.requires_subscription == Some(true) {
        return Err(Fail::Subscription);
    }
    if widget.drm == Some(true)
        || widget.blocked_by_fsk == Some(true)
        || widget.embeddable == Some(false)
    {
        return Err(Fail::Permission);
    }
    if widget.blocked_by_login_only == Some(true) {
        return Err(Fail::Authentication);
    }
    Ok(widget)
}

fn programme_title(data: &Document) -> Result<&str> {
    let widget = player(data)?;
    let embedded = widget
        .media_collection
        .as_ref()
        .and_then(|collection| collection["embedded"]["meta"]["title"].as_str());
    [widget.title.as_deref(), embedded, Some(data.title.as_str())]
        .into_iter()
        .flatten()
        .find_map(|s| text(s, 256))
        .ok_or(Fail::InvalidResponse)
}

fn protected(value: &Value) -> bool {
    [
        "drm",
        "drmProtected",
        "isEncrypted",
        "licenseUrl",
        "contentProtection",
        "isLive",
        "isGeoBlocked",
        "blockedByFsk",
        "blockedByLoginOnly",
        "requiresAuth",
        "requestHeaders",
        "headers",
        "license",
        "requiresLogin",
        "isTrailer",
        "isPreview",
        "requiresSubscription",
        "premium",
        "isDrm",
    ]
    .iter()
    .any(|key| !matches!(value[*key], Value::Null | Value::Bool(false)))
}

fn dimension(n: &Value) -> Option<u32> {
    n.as_u64()
        .filter(|n| (1..=65536).contains(n))
        .map(|v| v as u32)
}

fn audio_details(media: &Value, fallback: Option<&str>, label: &mut String) -> Option<String> {
    let mut languages = BTreeSet::new();
    let mut roles = BTreeSet::new();
    for audio in media["audios"].as_array().into_iter().flatten().take(32) {
        let Some(code) = audio["languageCode"].as_str().and_then(language) else {
            continue;
        };
        languages.insert(code);
        let role = audio["kind"].as_str().and_then(|s| text(s, 24));
        if roles.insert((code, role)) {
            let suffix = role.map_or_else(|| format!(" · {code}"), |r| format!(" · {code} ({r})"));
            if label.len() + suffix.len() <= 256 {
                label.push_str(&suffix);
            }
        }
    }
    // Multiple audio groups belong to the original master. Don't relabel
    // them all as the language of the picture or request child playlists.
    match languages.len() {
        0 => fallback.map(str::to_owned),
        1 => languages.first().map(|s| (*s).to_owned()),
        _ => None,
    }
}

fn media_denied(row: &Value) -> bool {
    protected(row)
        || row["audios"]
            .as_array()
            .is_some_and(|audio| audio.iter().any(protected))
}

fn file_path(row: &Value) -> Option<&str> {
    row["url"].as_str().and_then(https)?.split('?').next()
}

// A second declaration without the original rights flag must not
// recover a denied file. Keep unrelated qualities and subtitle files.
fn denied_paths(embedded: &Value) -> BTreeSet<&str> {
    let mut denied = BTreeSet::new();
    for (groups, entries) in [("streams", "media"), ("subtitles", "sources")] {
        for group in embedded[groups].as_array().into_iter().flatten() {
            let blocked = protected(group);
            for row in group[entries].as_array().into_iter().flatten() {
                if (blocked || media_denied(row))
                    && let Some(path) = file_path(row)
                {
                    denied.insert(path);
                }
            }
        }
    }
    denied
}

fn streams(data: &Document, links: &mut Links) -> Result<()> {
    let widget = player(data)?;
    let collection = widget.media_collection.as_ref().ok_or(Fail::Unavailable)?;
    let row = &collection["embedded"];

    let streams = row["streams"].as_array().ok_or(Fail::Unavailable)?;
    let denied = denied_paths(row);
    let mut files = BroadcastFiles::until(data.deadline);
    let mut video_count = 0;
    for stream in streams.iter().take(16) {
        if protected(stream) {
            continue;
        }
        let lang = stream["videoLanguageCode"].as_str().and_then(language);
        let label = stream["kindName"]
            .as_str()
            .or_else(|| stream["kind"].as_str())
            .and_then(|s| text(s, 64))
            .unwrap_or("ARD");
        let variant = stream["kind"]
            .as_str()
            .filter(|s| identifier(s) && s.len() <= 40)
            .unwrap_or("main");
        for media in stream["media"].as_array().into_iter().flatten().take(32) {
            let Some(url) = media["url"].as_str().and_then(https) else {
                continue;
            };
            if file_path(media).is_some_and(|p| denied.contains(p)) || video_count >= 48 {
                continue;
            }
            let mime = media["mimeType"].as_str().unwrap_or_default();
            let Some(format @ ("hls" | "mp4" | "webm")) = media_format(url, mime) else {
                continue;
            };
            let dims =
                dimension(&media["maxHResolutionPx"]).zip(dimension(&media["maxVResolutionPx"]));
            let height = dims.map_or(0, |(_, h)| h);
            let quality = media["forcedLabel"]
                .as_str()
                .and_then(|s| text(s, 80))
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    if height == 0 {
                        format.to_uppercase()
                    } else {
                        format!("{height}p")
                    }
                });
            let hdr = media["isHighDynamicRange"] == true;
            let key = format!(
                "v-{variant}-{}-{format}-{height}-{hdr}",
                lang.unwrap_or("und")
            );
            let mut name = format!("{label} · {quality}");
            let audio = audio_details(media, lang, &mut name);
            let mut track = video(&key, &name, url, format)?;
            track.width = dimension(&media["maxHResolutionPx"]);
            track.height = dimension(&media["maxVResolutionPx"]);
            track.language = audio;
            track.codec = media["videoCodec"]
                .as_str()
                .and_then(|s| text(s, 64))
                .map(str::to_owned);
            if hdr {
                track.dynamic_range = Some("hdr".into());
            }
            let role = media["forcedLabel"].as_str().and_then(|s| text(s, 80));
            if files.offer_variant(track, None, role) {
                video_count += 1;
            }
        }
    }
    if !files.has_video() {
        return Err(Fail::Unavailable);
    }
    for item in row["subtitles"].as_array().into_iter().flatten().take(16) {
        if protected(item) {
            continue;
        }
        let group_lang = item["languageCode"].as_str().and_then(language);
        let tag = item["kind"]
            .as_str()
            .filter(|v| identifier(v) && v.len() <= 48)
            .unwrap_or("sub");
        for source in item["sources"].as_array().into_iter().flatten().take(8) {
            let Some(url) = source["url"].as_str().and_then(https) else {
                continue;
            };
            if file_path(source).is_some_and(|p| denied.contains(p)) {
                continue;
            }
            let source_lang = source["languageCode"].as_str().and_then(language);
            if group_lang
                .zip(source_lang)
                .is_some_and(|(a, b)| !a.eq_ignore_ascii_case(b))
            {
                continue;
            }
            let lang = source_lang.or(group_lang).unwrap_or("und");
            let declared = source["kind"].as_str().unwrap_or_default();
            let hint = match declared.to_ascii_lowercase().as_str() {
                "webvtt" | "vtt" | "srt" | "text/vtt" | "text/srt" => declared,
                "xml" | "ttml" | "ebutt" | "ebu-tt" => continue,
                _ => "",
            };
            let Some(format @ ("vtt" | "srt")) = media_format(url, hint) else {
                continue;
            };
            let mut track = subtitle(
                &format!("sub-{tag}-{lang}-{format}"),
                lang,
                format,
                url.into(),
            );
            if tag != "sub" {
                track.label.push_str(&format!(" · {tag}"));
            }
            files.offer(track, None);
        }
    }
    files.publish(links)
}

impl Service for Ard {
    const VERSION: u32 = 6;
    const ID: &'static str = "org.omnira.de.ard";
    const NAME: &'static str = "ARD Mediathek";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str =
        "Frei verfügbare Filme, Serien und Dokumentationen der ARD Mediathek.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("home", "Startseite"),
        ("filme", "Filme"),
        ("serien", "Serien"),
        ("dokus", "Dokumentationen"),
        ("geschichte", "Geschichte"),
        ("investigativ", "Investigativ"),
    ];
    const HOME_FIELDS: &'static [&'static str] = &[
        "widgets.teasers.id",
        "widgets.teasers.coreAssetType",
        "widgets.teasers.title",
        "widgets.teasers.shortTitle",
        "widgets.teasers.links.target.id",
        "widgets.teasers.links.target.type",
        "widgets.teasers.images.*.src",
    ];
    const ORIGINS: &'static [&'static str] = &[API];
    const PROVIDER: &'static str = "ard";
    const RESOLVER: &'static str = API;
    const OPTIONAL_FEATURES: &'static [omnira_source_sdk::capabilities::Feature] = &[
        europe_video::publication::TIME_UTILITY,
        europe_video::publication::CATALOG_DATES,
    ];

    fn supports(id: &str, _: bool) -> bool {
        id_ok(id)
    }

    fn browse(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 || !Self::SECTIONS.iter().any(|(id, _)| *id == section) {
            return Err(Fail::Unsupported);
        }
        let body = if section == "home" {
            get_projected(&format!("{API}/{BASE}home"), Self::HOME_FIELDS)?
        } else {
            get_projected(
                &format!("{API}/{BASE}editorial/{section}"),
                Self::HOME_FIELDS,
            )?
        };
        front(&body)
    }

    fn search(encoded: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        let mut listing = Listing::default();
        for bucket in ["shows", "vods"] {
            let url = format!(
                "{API}/search-system/search/{bucket}/ard?query={encoded}&pageSize=30&platform=MEDIA_THEK&sortingCriteria=SCORE_DESC"
            );
            let data: Widget = decode(&get_projected(&url, SEARCH_FIELDS)?)?;
            listing.extend(&data.teasers);
        }
        Ok(listing.search_page(encoded))
    }

    fn details(path: &str) -> Result<BookDetails> {
        let (bucket, _) = parse(path)?;
        let data = load(path, true)?;
        let (desc, image, genres) = if bucket == "grouping" {
            (
                data.synopsis.as_deref(),
                data.hero_image
                    .as_ref()
                    .and_then(picture)
                    .or_else(|| data.image.as_ref().and_then(picture)),
                tags(None, data.publication_service.as_ref()),
            )
        } else {
            let widget = player(&data)?;
            (
                widget.synopsis.as_deref().or_else(|| {
                    widget.media_collection.as_ref()?["embedded"]["meta"]["synopsis"].as_str()
                }),
                widget
                    .image
                    .as_ref()
                    .and_then(picture)
                    .or_else(|| widget.images.as_ref()?.values().find_map(picture))
                    .or_else(|| {
                        // A page-level picture may belong to a different
                        // programme when the gateway wrapped the chosen player.
                        if data.id.as_deref() != Some(parse(path).ok()?.1) {
                            return None;
                        }
                        data.image
                            .as_ref()
                            .and_then(picture)
                            .or_else(|| data.hero_image.as_ref().and_then(picture))
                    }),
                tags(
                    widget.maturity_content_rating.as_deref(),
                    widget.publication_service.as_ref(),
                ),
            )
        };
        Ok(BookDetails {
            key: format!("{API}/{path}"),
            title: if bucket == "grouping" {
                text(&data.title, 256).ok_or(Fail::InvalidResponse)?
            } else {
                programme_title(&data)?
            }
            .into(),
            description: desc
                .filter(|s| s.len() <= 16_384 && !s.trim().is_empty())
                .map(str::to_owned),
            author: None,
            cover_url: image,
            status: None,
            genres,
        })
    }

    fn edition(path: &str) -> Result<Edition<'static>> {
        Ok(if parse(path)?.0 == "grouping" {
            Edition::series()
        } else {
            Edition::movie()
        })
    }

    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let (bucket, id) = parse(path)?;
        let data = load(path, false)?;
        if bucket == "grouping" {
            return seasons(data, |url| {
                let (body, clock) = europe_video::get_timed_projected(url, ASSET_FIELDS)?;
                let mut widget: Widget = decode(&body)?;
                widget.limit_teasers(clock)?;
                Ok(widget)
            });
        }
        streams(&data, &mut Links::default())?;
        Ok(vec![Programme::single(id, programme_title(&data)?)])
    }

    fn selected(id: &str, _: bool, links: &mut Links) -> Result<()> {
        if !id_ok(id) {
            return Err(Fail::Permission);
        }
        streams(&load(&format!("{BASE}item/{id}"), false)?, links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::{ExtendedSource, content::Request};

    #[test]
    fn image_service_only_accepts_the_public_width_template() {
        let make = |raw: &str| {
            picture(&Image {
                src: Some(raw.into()),
            })
        };
        let suffix = "?w={width}&ch=0123456789abcdef";
        let good = format!("{COVER}image-service/images/cover{suffix}");
        assert_eq!(
            make(&good),
            Some(format!("{COVER}image-service/images/cover"))
        );
        for invalid in [
            format!("{good}&w=100"),
            format!("{good}&token=unknown"),
            good.replace("abcdef", "xyz123"),
            good.replace(COVER, PICTURES),
            good.replace("images/", "images/../"),
            good.replace("images/", "not-images/"),
            good.replace("w={width}", "w=large"),
        ] {
            assert!(make(&invalid).is_none())
        }
    }

    #[test]
    fn projections_fit_the_v1_host_without_losing_episode_bounds() {
        for paths in [
            Ard::HOME_FIELDS,
            DETAIL_FIELDS,
            GROUP_FIELDS,
            ASSET_FIELDS,
            SEARCH_FIELDS,
            PLAYER_FIELDS,
        ] {
            assert!((1..=16).contains(&paths.len()));
        }
        assert!(GROUP_FIELDS.contains(&"widgets.teasers.availableFrom"));
        assert!(ASSET_FIELDS.contains(&"teasers.availableTo"));
    }

    #[test]
    fn home_projection_is_optional_for_older_hosts() {
        let features = Guest::default().capabilities();
        let mut masks = features
            .iter()
            .filter(|cap| cap.id == "host.json_projection");
        let mask = masks.next().expect("ARD home mask");
        assert_eq!(mask.version, 1);
        assert!(!mask.required);
        assert!(masks.next().is_none());
    }

    #[test]
    fn search_and_browse_use_the_target_id_and_hide_external_and_live_rows() {
        let raw = r#"{"teasers":[
          {"id":"row","coreAssetType":"SERIES","links":{"target":{"id":"seriesA"}},"title":"Series"},
          {"id":"episode","coreAssetType":"MOVIE","shortTitle":"Film"},
          {"id":"live","coreAssetType":"TV_LIVESTREAM","title":"Live"},
          {"id":"foreign","coreAssetType":"MOVIE","links":{"target":{"type":"urn:external"}},"title":"Foreign"},
          {"id":"page","title":"Promo"},
          {"id":"bad/../x","coreAssetType":"MOVIE","title":"Unsafe"}
        ]}"#;
        let group: Widget = decode(raw).expect("titles");
        let mut listing = Listing::default();
        listing.extend(&group.teasers);
        let page = listing.page();
        assert_eq!(page.books.len(), 2);
        assert_eq!(page.books[0].key, format!("{API}/{BASE}grouping/seriesA"));
        let request = Request {
            work_key: format!("{BASE}grouping/seriesA"),
            cursor: None,
            part_key: None,
            asset_key: None,
        };
        let offline = Guest::default()
            .content(&request)
            .expect("offline descriptor");
        assert_eq!(offline.work.kind, "series");
        assert!(offline.work.parts.is_empty());
        assert!(Ard::edition("page-gateway/pages/ard/item/a?alternate=b").is_err());
    }

    #[test]
    fn search_matches_all_terms_across_a_broadcast_time_and_keeps_ties_stable() {
        let shows: Widget = decode(
            r#"{"teasers":[
            {"coreAssetType":"INFINITE_SERIES","title":"Brief Report","id":"group"},
            {"coreAssetType":"SERIES","title":"Other","id":"other"}
        ]}"#,
        )
        .unwrap();
        let videos: Widget = decode(
            r#"{"teasers":[
            {"coreAssetType":"EPISODE","shortTitle":"Brief Report 19:00, 06.07.2025","id":"older"},
            {"coreAssetType":"EPISODE","shortTitle":"Brief Report 19:00, 07.07.2025","id":"edition"}
        ]}"#,
        )
        .unwrap();
        let list = |query| {
            let mut listing = Listing::default();
            listing.extend(&shows.teasers);
            listing.extend(&videos.teasers);
            listing.search_page(&encode_query_component(query)).books
        };
        let dated = list("brief report 07.07.2025");
        assert_eq!(dated[0].key, format!("{API}/{BASE}item/edition"));
        assert_eq!(dated[1].key, format!("{API}/{BASE}grouping/group"));
        assert_eq!(dated[2].title, "Other");
        assert_eq!(dated[3].key, format!("{API}/{BASE}item/older"));
        let broad = list("Brief Report");
        assert_eq!(broad[0].key, format!("{API}/{BASE}grouping/group"));
        assert_eq!(broad[1].key, format!("{API}/{BASE}item/older"));
        assert_eq!(broad[2].key, format!("{API}/{BASE}item/edition"));
    }

    #[test]
    fn large_home_keeps_the_first_128_distinct_eligible_targets_in_rail_order() {
        let mut widgets = Vec::new();
        let mut expected = Vec::new();
        let mut next: usize = 0;
        for rail in 0..31 {
            let mut teasers = Vec::new();
            for _ in 0..(12 + usize::from(rail < 17)) {
                let i = next;
                next += 1;
                let target = if i.is_multiple_of(15) {
                    i.saturating_sub(1)
                } else {
                    i
                };
                let kind = if target.is_multiple_of(2) {
                    "SERIES"
                } else {
                    "MOVIE"
                };
                let key = format!("show{target}");
                let mut row = serde_json::json!({
                    "id": format!("tile{i}"),
                    "links": {"target":{"id":key, "type":"item"}},
                    "coreAssetType":kind,
                    "title":format!("Folge {i}"),
                    "images":{"wide":{"src":format!("{PICTURES}cover/{i}/{{width}}.jpg")}},
                    "synopsis":"s".repeat(1_000),
                    "show":{"longSynopsis":"t".repeat(2_959)}
                });
                if i.is_multiple_of(17) {
                    row["coreAssetType"] = "LIVESTREAM".into();
                } else if i.is_multiple_of(19) {
                    row["links"]["target"]["type"] = "urn:external".into();
                } else if expected.len() < 128 && !expected.iter().any(|(id, _)| *id == target) {
                    expected.push((target, i));
                }
                teasers.push(row);
            }
            widgets.push(serde_json::json!({"teasers":teasers}));
        }
        assert_eq!(next, 389);
        let mut home = serde_json::json!({"widgets":widgets});
        let spare = 1_630_000 - home.to_string().len();
        home["widgets"][0]["teasers"][0]["show"]["longSynopsis"] = "t".repeat(2_959 + spare).into();
        let mut body = home.to_string();
        assert_eq!(body.len(), 1_630_000);
        let page = front(&body).expect("bounded home");
        assert_eq!(page.books.len(), 128);
        assert!(!page.has_next_page);
        assert_eq!(expected.len(), 128);
        for (book, (id, n)) in page.books.iter().zip(expected) {
            let bucket = if id.is_multiple_of(2) {
                "grouping"
            } else {
                "item"
            };
            assert_eq!(book.key, format!("{API}/{BASE}{bucket}/show{id}"));
            assert_eq!(book.title, format!("Folge {n}"));
            assert_eq!(book.cover_url, Some(format!("{PICTURES}cover/{n}/480.jpg")));
        }
        body.pop();
        assert!(matches!(front(&body), Err(Fail::InvalidResponse)));
    }

    #[test]
    fn a_closed_teaser_cannot_reappear_at_a_new_ordinal_on_reload() {
        let mut data: Document = decode(
            r#"{"title":"Series","widgets":[
            {"id":"season","compilationType":"itemsOfSeason","seasonNumber":1,
             "pagination":{"totalElements":2},
             "teasers":[{"id":"old","availableTo":"2023-05-01T00:00:00Z","title":"Old"}]}
        ]}"#,
        )
        .unwrap();
        data.widgets[0].limit_teasers(Default::default()).unwrap();
        let rows = seasons(data, |_| {
            decode(
                r#"{"id":"season",
            "pagination":{"totalElements":2,"pageNumber":0},
            "teasers":[{"id":"old","title":"Old"},{"id":"new","title":"Second"}]}"#,
            )
        })
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "new");
        assert_eq!(rows[0].number, Some(2));
    }

    #[test]
    fn distant_season_reloads_from_zero_and_rejects_partial_lists() {
        let doc = || {
            decode::<Document>(r#"{"id":"seriesA","title":"Series","widgets":[
          {"compilationType":"itemsOfSeason","seasonNumber":"2","id":"seasonA",
           "pagination":{"totalElements":3},"teasers":[{"id":"first","title":"A"}]},
          {"compilationType":"moreLikeThis","id":"shelf","teasers":[{"id":"unrelated","title":"Other"}]}
        ]}"#).expect("grouping")
        };
        let mut requested = 0;
        let episodes=seasons(doc(),|url|{
            assert_eq!(url,format!("{API}/page-gateway/widgets/ard/asset/seasonA?pageNumber={requested}&pageSize=200&embedded=true"));
            requested+=1;
            if requested==1{
                decode(r#"{"id":"seasonA","pagination":{"pageNumber":0,"totalElements":3},"teasers":[{"id":"first","title":"A"},{"id":"second","title":"B"}]}"#)
            }else{
                decode(r#"{"id":"seasonA","pagination":{"pageNumber":1,"totalElements":3},"teasers":[{"id":"third","title":"C"}]}"#)
            }
        }).expect("all linked episodes");
        assert_eq!(requested, 2);
        assert_eq!(episodes.len(), 3);
        assert_eq!(episodes[2].id, "third");
        assert_eq!(episodes[2].season, Some(2));
        assert_eq!(episodes[2].number, Some(3));
        assert!(matches!(
            seasons(doc(), |_| Err(Fail::Network)),
            Err(Fail::Network)
        ));
        assert!(matches!(
            seasons(doc(), |_| decode(
                r#"{"id":"unrelated","teasers":[{"id":"wrong","title":"C"}]}"#
            )),
            Err(Fail::Stale)
        ));
    }

    #[test]
    fn rolling_show_pages_keep_the_dated_item_and_detect_a_changed_boundary() {
        fn rows(changed: bool) -> Vec<Programme> {
            let group = decode(
                r#"{"id":"updates","title":"Updates","widgets":[{
                "id":"feed","compilationType":"itemsOfShow",
                "pagination":{"pageNumber":0,"pageSize":48,"totalElements":540},
                "teasers":[{"id":"id0","shortTitle":"Today"}]}]}"#,
            )
            .unwrap();
            let mut requests = 0;
            let episodes = seasons(group, |url| {
                let page = requests;
                requests += 1;
                assert_eq!(url, format!("{API}/page-gateway/widgets/ard/asset/feed?pageNumber={page}&pageSize=200&embedded=true"));
                let teasers: Vec<_> = (page * 200..page * 200 + 200).map(|n| {
                    let id = if changed && n == 255 { "new".into() } else { format!("id{n}") };
                    serde_json::json!({
                        "id":format!("card{n}"), "coreAssetType":"EPISODE",
                        "links":{"target":{"id":id}},
                        "shortTitle":format!("Broadcast {n}"),
                    })
                }).collect();
                decode(&serde_json::json!({
                    "id":"feed","compilationType":"itemsOfShow",
                    "pagination":{"pageNumber":page,"pageSize":200,"totalElements":540},
                    "teasers":teasers,
                }).to_string())
            }).expect("rolling window");
            assert_eq!(requests, 2);
            assert_eq!(episodes.len(), 400);
            episodes
        }

        let mut request = Request {
            work_key: format!("{BASE}grouping/updates"),
            cursor: None,
            part_key: None,
            asset_key: None,
        };
        let first = europe_video::index::<Ard>(&request, Edition::series(), rows(false)).unwrap();
        assert_eq!(first.work.parts.len(), 256);
        request.cursor = first.next_cursor;
        assert_eq!(request.cursor.as_deref(), Some("256.id255"));
        assert!(matches!(
            europe_video::index::<Ard>(&request, Edition::series(), rows(true)),
            Err(Fail::Stale)
        ));
        let end = europe_video::index::<Ard>(&request, Edition::series(), rows(false)).unwrap();
        assert!(end.next_cursor.is_none());
        assert_eq!(end.work.parts.len(), 144);
        let episode = &end.work.parts[375 - 256];
        assert_eq!(episode.key, "item-id375");
        assert_eq!(episode.title, "Broadcast 375");
        assert!(episode.number.is_none() && episode.collection_key.is_none());
        assert_eq!(
            episode.segments[0].tracks[0].deferred_key.as_deref(),
            Some("links.v1.builtin.ard.s.id375")
        );
    }

    #[test]
    fn long_seasons_cannot_push_out_short_or_later_seasons() {
        let season =
            |n, count| {
                decode::<Widget>(&serde_json::json!({
            "id":format!("season{n}"),"compilationType":"itemsOfSeason","seasonNumber":n,
            "pagination":{"pageNumber":0,"totalElements":count},
            "teasers":[{"id":format!("item{n}"),"title":"First"}]
        }).to_string()).unwrap()
            };
        assert_eq!(
            windows(&[season(5, 600), season(1, 1), season(2, 1)]).unwrap(),
            vec![498, 1, 1]
        );
        let mut data = decode::<Document>(r#"{"title":"Series","widgets":[]}"#).unwrap();
        data.widgets = (1..=5).map(|n| season(n, 300)).collect();
        let rows = seasons(data, |_| panic!("must stay within the embedded overview")).unwrap();
        assert_eq!(rows.len(), 5);
        for (n, episode) in rows.iter().enumerate() {
            assert_eq!(episode.season, Some(n as u32 + 1));
            assert_eq!(episode.number, Some(1));
            assert_eq!(episode.id, format!("item{}", n + 1));
        }
    }

    #[test]
    fn a_sliding_or_short_asset_page_cannot_change_the_approved_selection() {
        let group = || {
            decode(r#"{"title":"Series","widgets":[{"id":"season","seasonNumber":"3","compilationType":"itemsOfSeason","pagination":{"totalElements":3},"teasers":[{"id":"a","title":"One"}]}]}"#).unwrap()
        };
        for bad in [
            r#"{"id":"season","pagination":{"totalElements":3,"pageNumber":0},"teasers":[{"id":"b","title":"Two"}]}"#,
            r#"{"id":"season","pagination":{"totalElements":3,"pageSize":2,"pageNumber":0},"teasers":[{"id":"a","title":"One"}]}"#,
            r#"{"id":"season","seasonNumber":"4","pagination":{"totalElements":3},"teasers":[{"id":"a","title":"One"}]}"#,
        ] {
            assert!(matches!(
                seasons(group(), |_| decode(bad)),
                Err(Fail::Stale)
            ));
        }
        let mut i = 0;
        let result = seasons(group(), |_| {
            let page = i;
            i += 1;
            decode(&serde_json::json!({"id":"season","pagination":{"pageNumber":page,"pageSize":1,"totalElements":3},"teasers":[{"id":"a","title":"One"}]}).to_string())
        });
        assert!(matches!(result, Err(Fail::Stale)));
        assert_eq!(i, 2);
    }

    #[test]
    fn master_audio_roles_and_distinct_sidecars_follow_only_the_selected_player() {
        let raw = r#"{"id":"page","title":"Report","widgets":[
            {"id":"other","type":"player_live","mediaCollection":{"embedded":{"streams":[]}}},
            {"id":"chosen","type":"player_ondemand","embeddable":true,"title":"Selected report",
                "maturityContentRating":"FSK 6",
                "publicationService":{"name":"Station","publisherType":"Regional"},
                "mediaCollection":{"embedded":{
                    "streams":[{"kind":"main","videoLanguageCode":"de","media":[
                        {"url":"https://cdn.test/a.m3u8","mimeType":"video/mp4"},
                        {"url":"https://cdn.test/a.m3u8","audios":[
                            {"languageCode":"de","kind":"standard"},
                            {"languageCode":"fr","kind":"description"}]},
                        {"url":"https://cdn.test/b.m3u8","audios":[{"languageCode":"en"}]}
                    ]}],
                    "subtitles":[
                        {"languageCode":"de","kind":"cc","sources":[
                            {"url":"https://cdn.test/a.vtt"},
                            {"url":"https://cdn.test/b.vtt"},
                            {"url":"https://cdn.test/blocked.vtt","drm":true}]},
                        {"languageCode":"fr","requiresAuth":true,"sources":[
                            {"url":"https://cdn.test/login.vtt"}]}
                    ]
                }}
            }
        ]}"#;
        let data = document("item", "chosen", raw).unwrap();
        assert_eq!(programme_title(&data).unwrap(), "Selected report");
        let widget = player(&data).unwrap();
        assert_eq!(
            tags(
                widget.maturity_content_rating.as_deref(),
                widget.publication_service.as_ref()
            ),
            ["FSK 6", "Station", "Regional"]
        );
        let mut links = Links::default();
        streams(&data, &mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 4);
        assert!(tracks[0].adaptive && tracks[0].label.contains("fr (description)"));
        assert!(tracks[0].language.is_none());
        assert_eq!(tracks[1].language.as_deref(), Some("en"));
        assert_ne!(tracks[2].key, tracks[3].key);
    }

    #[test]
    fn a_target_cannot_move_between_two_numbered_seasons() {
        let data = decode(r#"{"title":"Show","widgets":[
            {"compilationType":"itemsOfSeason","seasonNumber":2,"teasers":[{"id":"one","title":"A"}]},
            {"compilationType":"itemsOfSeason","seasonNumber":3,"teasers":[{"id":"one","title":"B"}]}
        ]}"#).unwrap();
        assert!(matches!(
            seasons(data, |_| panic!("no continuation")),
            Err(Fail::Stale)
        ));
    }

    #[test]
    fn a_published_end_cannot_be_ignored_when_malformed() {
        let raw = SAMPLE.replace(
            "\"isGeoBlocked\":false",
            r#""meta":{"availableToDateTime":true}"#,
        );
        let item = document("item", "filmA", &raw).unwrap();
        assert!(matches!(
            available_until(player(&item).unwrap(), Default::default()),
            Err(Fail::InvalidResponse)
        ));
    }

    const SAMPLE: &str = r#"{"id":"filmA","title":"Report","coreAssetType":"MOVIE","widgets":[
      {"type":"editorial","title":"Other"},
      {"type":"player_ondemand","embeddable":true,"mediaCollection":{"embedded":{
        "isGeoBlocked":false,
        "streams":[{"kind":"main","videoLanguageCode":"de","media":[
          {"url":"https://video.test/movie.m3u8","mimeType":"application/x-mpegURL","maxHResolutionPx":1920,"maxVResolutionPx":1080,"forcedLabel":"HD"},
          {"url":"https://video.test/small.mp4","maxHResolutionPx":960,"maxVResolutionPx":540},
          {"url":"https://video.test/locked.mp4","drm":true},
          {"url":"http://video.test/invalid.mp4"}]}],
        "subtitles":[{"languageCode":"de","sources":[{"url":"https://subs.test/film.vtt"},{"url":"https://subs.test/film.xml"}]}]
      }}}
    ]}"#;
    #[test]
    fn selected_item_preserves_clear_video_and_webvtt_only() {
        let item = document("item", "filmA", SAMPLE).expect("item");
        let mut links = Links::default();
        streams(&item, &mut links).expect("links");
        let rows = links
            .segment(Edition::movie(), "video")
            .expect("tracks")
            .tracks;
        assert_eq!(rows.len(), 3);
        assert!(rows[0].adaptive);
        assert_eq!(rows[0].height, Some(1080));
        assert_eq!(rows[1].format.as_deref(), Some("mp4"));
        assert_eq!(rows[2].kind, "subtitle");
        assert!(rows.iter().all(|r| !r.download && !r.cast));
    }
    #[test]
    fn no_playback_on_region_age_or_embed_denial_or_changed_identity() {
        assert!(matches!(
            document("item", "filmB", SAMPLE),
            Err(Fail::Stale)
        ));
        for (from, to) in [
            ("\"isGeoBlocked\":false", "\"isGeoBlocked\":true"),
            ("\"embeddable\":true", "\"embeddable\":false"),
            ("\"embeddable\":true", "\"blockedByFsk\":true"),
        ] {
            let data = document("item", "filmA", &SAMPLE.replace(from, to)).expect("item");
            assert!(streams(&data, &mut Links::default()).is_err());
        }
    }

    #[test]
    fn only_the_selected_on_demand_widget_can_identify_a_distinct_item_page() {
        let page = SAMPLE.replace(
            r#""type":"player_ondemand""#,
            r#""type":"player_ondemand","id":"filmB""#,
        );
        let data = document("item", "filmB", &page).expect("exact player");
        streams(&data, &mut Links::default()).expect("clear video");
        assert!(matches!(
            document("grouping", "filmB", &page),
            Err(Fail::Stale)
        ));
        assert!(matches!(document("item", "filmA", &page), Err(Fail::Stale)));
        let later = page.replace(
            r#"{"type":"editorial""#,
            r#"{"type":"player_ondemand","id":"other","embeddable":true"#,
        );
        let data = document("item", "filmB", &later).expect("exact player after recommendation");
        streams(&data, &mut Links::default()).expect("selected widget media");
        let ambiguous = later.replace("\"other\"", "\"filmB\"");
        assert!(matches!(
            document("item", "filmB", &ambiguous),
            Err(Fail::Stale)
        ));
        let missing = page.replace(r#""embeddable":true,"#, "");
        assert!(matches!(
            document("item", "filmB", &missing),
            Err(Fail::Permission)
        ));
        let locked = page.replace(
            r#""embeddable":true"#,
            r#""embeddable":true,"blockedByLoginOnly":true"#,
        );
        let data = document("item", "filmB", &locked).expect("same player");
        assert!(matches!(
            streams(&data, &mut Links::default()),
            Err(Fail::Authentication)
        ));
    }
}
