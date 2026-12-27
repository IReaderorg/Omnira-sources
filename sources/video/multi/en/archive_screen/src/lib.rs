//! Archive Screen. See NOTICE for the upstream workflow and licensing scope.
//! A listing is a record, not authorization to play any of its files.
// The manifest also links this extractor for independent install and review.
#[path = "../../../../../../extractors/archive_screen_media/src/records.rs"]
mod records;

use nextreader_source_sdk::{
    ExtendedSource, Source,
    capabilities::{CONTENT, Capability, DEPENDENCIES, Failure, METADATA, PLAYBACK_INDEX, RESOLVE},
    content::{Page, Request, Track, Work},
    dependencies::Requirement,
    protocol::*,
    simple::encode_query_component,
    templates::media::{Edition, season},
};
use records::{ORIGIN, SERVICE, identifier, text};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Screen;

nextreader_source_sdk::export_extended_source!(Screen);

fn work_id(key: &str) -> Result<&str, Failure> {
    identifier(key.strip_prefix("details/").ok_or(Failure::Permission)?)
}

fn book_id(key: &str) -> Result<&str, Failure> {
    work_id(
        key.strip_prefix(ORIGIN)
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(Failure::Permission)?,
    )
}

fn catalog(
    query: Option<&str>,
    sort: &str,
    page: u32,
    filters: &[FilterValue],
) -> Result<BookPage, Failure> {
    const ROWS: u64 = 24;
    if !(1..=500).contains(&page) || !filters.is_empty() {
        return Err(Failure::InvalidResponse);
    }
    let mut q = String::from("mediatype:(movies) AND (");
    for (i, scheme) in ["https", "http"].into_iter().enumerate() {
        if i != 0 {
            q.push_str(" OR ");
        }
        q.push_str(&format!(
            "licenseurl:\"{scheme}://creativecommons.org/licenses/by/4.0/\" OR licenseurl:\"{scheme}://creativecommons.org/licenses/by-sa/4.0/\""
        ));
    }
    q.push(')');
    if let Some(value) = query {
        let value = value.trim();
        if value.is_empty()
            || value.len() > 256
            || value.contains(['"', '\\'])
            || value.chars().any(char::is_control)
        {
            return Err(Failure::InvalidResponse);
        }
        q.push_str(&format!(" AND title:\"{value}\""));
    }
    let mut path = format!("/advancedsearch.php?q={}", encode_query_component(&q));
    for field in [
        "identifier",
        "title",
        "creator",
        "mediatype",
        "licenseurl",
        "is_dark",
        "dark",
        "private",
        "restricted",
        "access-restricted-item",
        "access_restricted_item",
        "noindex",
        "login-required",
        "is_access_restricted",
    ] {
        path.push_str("&fl[]=");
        path.push_str(field);
    }
    path.push_str(&format!(
        "&sort[]={}&sort[]=identifier%20asc&rows={ROWS}&page={page}&output=json",
        encode_query_component(sort)
    ));
    let data = records::get(&path)?;
    let response = &data["response"];
    let docs = response["docs"]
        .as_array()
        .ok_or(Failure::InvalidResponse)?;
    let start = u64::from(page - 1) * ROWS;
    let total = response["numFound"]
        .as_u64()
        .ok_or(Failure::InvalidResponse)?;
    if response["start"].as_u64() != Some(start)
        || docs.len() as u64 != ROWS.min(total.saturating_sub(start))
    {
        return Err(Failure::InvalidResponse);
    }
    let mut books = Vec::new();
    let mut seen = BTreeSet::new();
    for row in docs.iter().filter(|row| records::eligible(row)) {
        let Some(id) = row["identifier"]
            .as_str()
            .and_then(|id| identifier(id).ok())
        else {
            continue;
        };
        let Some(title) = text(&row["title"]) else {
            continue;
        };
        if seen.insert(id) {
            books.push(BookItem {
                key: format!("{ORIGIN}/details/{id}"),
                title: title.into(),
                author: text(&row["creator"]).map(str::to_owned),
                cover_url: None,
            });
        }
    }
    Ok(BookPage {
        books,
        has_next_page: page < 500 && start + ROWS < total,
    })
}

impl Source for Screen {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.nextreader.local.archive.screen".into(),
            name: "Archive Screen".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![ORIGIN.into()],
            supports_latest: true,
            description: "Licensed film and episode records with creator credits. Requires Archive Screen Media for playback.".into(),
        }
    }

    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        let sort = match listing {
            "popular" => "downloads desc",
            "latest" => "publicdate desc",
            _ => return Err(Failure::Unsupported.into()),
        };
        catalog(None, sort, page, filters).map_err(String::from)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        catalog(Some(query), "downloads desc", page, filters).map_err(String::from)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        let id = book_id(key)?;
        let data = records::metadata(id)?;
        let record = &data["metadata"];
        let creator = text(&record["creator"]).ok_or(Failure::Permission)?;
        let license = records::license(record).ok_or(Failure::Permission)?;
        Ok(BookDetails {
            key: key.into(),
            title: text(&record["title"])
                .ok_or(Failure::InvalidResponse)?
                .into(),
            author: Some(creator.into()),
            description: Some(format!("{creator}\n{license}\n{ORIGIN}/details/{id}")),
            status: None,
            genres: Vec::new(),
            cover_url: None,
        })
    }

    fn get_chapters(&self, key: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        book_id(key)?;
        Ok(ChapterPage {
            chapters: Vec::new(),
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err(Failure::Unsupported.into())
    }
}

impl ExtendedSource for Screen {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            METADATA.required(),
            DEPENDENCIES.required(),
        ]
    }

    fn dependencies(&self) -> Result<Vec<Requirement>, Failure> {
        Ok(vec![Requirement {
            id: SERVICE.into(),
            min_version: 1,
            max_version: None,
            sha256: None,
        }])
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        if request.cursor.is_some() || request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        work_id(&request.work_key)?;
        Ok(Work::playback_catalog(&request.work_key, "mixed", "Archive Screen").into())
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        if request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let id = work_id(&request.work_key)?;
        let next = request
            .cursor
            .as_deref()
            .map(records::selection)
            .transpose()?;
        if next.is_some_and(|(owner, _)| owner != id) {
            return Err(Failure::Permission);
        }
        let data = records::metadata(id)?;
        let items = records::originals(&data)?;
        // Four catalog windows cover the host's entire 512-part allowance.
        const WINDOW: usize = 128;
        let start = match next {
            None => 0,
            Some((_, key)) => items
                .iter()
                .position(|item| item.id == key)
                .filter(|n| *n > 0 && n.is_multiple_of(WINDOW))
                .ok_or(Failure::Stale)?,
        };
        let mut groups = BTreeMap::new();
        let mut parts = Vec::new();
        for (index, item) in items.iter().enumerate().skip(start).take(WINDOW) {
            let field = |name: &str| {
                records::number(&item.source[name]).or_else(|| {
                    (items.len() == 1)
                        .then(|| records::number(&data["metadata"][name]))
                        .flatten()
                })
            };
            let episode = field("episode");
            let edition = if episode.is_some() {
                Edition::series()
            } else {
                Edition::movie()
            };
            let title = text(&item.source["title"])
                .or_else(|| {
                    if items.len() == 1 {
                        text(&data["metadata"]["title"])
                    } else {
                        None
                    }
                })
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Original {}", index + 1));
            let mut track = Track::extracted(
                "archive",
                "video",
                "Internet Archive",
                SERVICE,
                &format!("{id}.{}", item.id),
            )
            .map_err(|_| Failure::InvalidResponse)?;
            track.seekable = true;
            let mut part =
                edition.part(item.id, &title, vec![edition.segment("video", vec![track])]);
            if let Some(n) = episode {
                part.number = Some(n.to_string());
                if let Some(s) = field("season") {
                    let group = groups.entry(s).or_insert_with(|| {
                        season(&format!("season-{s}"), &format!("Season {s}"), Some(s))
                    });
                    part.collection_key = Some(group.key.clone());
                }
            }
            parts.push(part);
        }
        Ok(Page {
            work: Work {
                key: request.work_key.clone(),
                kind: "mixed".into(),
                title: "Archive Screen".into(),
                collections: groups.into_values().collect(),
                parts,
                ..Work::default()
            },
            next_cursor: items
                .get(start + WINDOW)
                .map(|item| format!("{id}.{}", item.id)),
        })
    }
}
