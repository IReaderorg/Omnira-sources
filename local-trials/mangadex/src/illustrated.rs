//! Only approved resolve calls may fetch a feed or propose a page origin.
use super::*;
use nextreader_source_sdk::{
    ExtendedSource,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{MetadataValue, Page, Part, Request, Segment, Track, Work},
};

fn failure(error: String) -> Failure {
    match error.as_str() {
        DENIED => Failure::Permission,
        INVALID => Failure::InvalidResponse,
        "source.rate_limited" => Failure::RateLimited,
        "source.verification" => Failure::Verification,
        "source.unavailable" => Failure::Unavailable,
        "source.stale" => Failure::Stale,
        _ => Failure::Network,
    }
}

fn edition(query: &Request) -> Result<(&str, &str), Failure> {
    if query.work_key.contains('?') || query.asset_key.is_some() {
        return Err(Failure::Unsupported);
    }
    // Only the declared, normalized language path may enter media requests.
    // Older hosts strip the suffix. Never substitute a different edition.
    work_parts(&query.work_key).map_err(|_| Failure::Unsupported)
}

impl ExtendedSource for MangaDex {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
            Capability::optional("source.illustrated.language", 1),
        ]
    }

    fn content(&self, query: &Request) -> Result<Page, Failure> {
        let (_, language) = edition(query)?;
        if query.part_key.is_some() || query.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let mut work = Work::illustrated_catalog(&query.work_key, "manga", "MangaDex");
        work.language = Some(language.into());
        Ok(work.into())
    }

    fn resolve(&self, query: &Request) -> Result<Page, Failure> {
        let (book, lang) = edition(query)?;
        let mut work = Work {
            key: query.work_key.clone(),
            kind: "manga".into(),
            title: "MangaDex".into(),
            language: Some(lang.into()),
            ..Work::default()
        };
        if let Some(key) = &query.part_key {
            if query.cursor.is_some() {
                return Err(Failure::Unsupported);
            }
            let id = key
                .strip_prefix("chapter/")
                .filter(|id| uuid(id))
                .ok_or(Failure::Permission)?;
            // Resolve just this chapter. Check the current parent and edition
            // before asking At-Home for any temporary page addresses.
            let reply = request(&format!(
                "/chapter/{id}?includes%5B%5D=manga&includes%5B%5D=scanlation_group"
            ))
            .map_err(failure)?;
            let mut part = selected(&reply["data"], id, book, lang)?;
            let count = part_pages(&reply["data"])?;
            let pages = chapters::at_home(id).map_err(failure)?;
            part.segments = segments(&pages, count)?;
            work.parts.push(part);
            return Ok(work.into());
        }

        let page = page_number(query.cursor.as_deref())?;
        let feed = chapters::feed(book, lang, page).map_err(failure)?;
        if feed.chapters.is_empty() || (page == 4 && feed.has_next_page) {
            return Err(Failure::Unavailable);
        }
        work.parts = feed
            .chapters
            .into_iter()
            .map(|chapter| part(chapter, lang))
            .collect();
        Ok(Page {
            work,
            next_cursor: feed.has_next_page.then(|| (page + 1).to_string()),
        })
    }
}

fn page_number(cursor: Option<&str>) -> Result<u32, Failure> {
    // An approved illustrated index allows at most four host calls.
    match cursor {
        None => Ok(1),
        Some("2") => Ok(2),
        Some("3") => Ok(3),
        Some("4") => Ok(4),
        _ => Err(Failure::InvalidResponse),
    }
}

fn part(item: ChapterItem, lang: &str) -> Part {
    Part {
        key: item.key.trim_start_matches("https://mangadex.org/").into(),
        kind: "chapter".into(),
        title: item.title,
        language: Some(lang.into()),
        ..Part::default()
    }
}

fn selected(row: &Value, id: &str, book: &str, lang: &str) -> Result<Part, Failure> {
    if row["id"] != id {
        return Err(Failure::Stale);
    }
    let mut parents = row["relationships"]
        .as_array()
        .ok_or(Failure::InvalidResponse)?
        .iter()
        .filter(|r| r["type"] == "manga");
    let parent = parents.next().ok_or(Failure::InvalidResponse)?;
    if parents.next().is_some()
        || parent["id"] != book
        || parent["attributes"]["contentRating"] != "safe"
    {
        return Err(Failure::Permission);
    }
    let item = chapters::chapter(row, book, lang)
        .map_err(failure)?
        .ok_or(Failure::Stale)?;
    Ok(part(item, lang))
}

fn part_pages(row: &Value) -> Result<u64, Failure> {
    row["attributes"]["pages"]
        .as_u64()
        .filter(|count| (1..=512).contains(count))
        .ok_or(Failure::InvalidResponse)
}

fn assigned(origin: &str) -> bool {
    let Some(authority) = origin.strip_prefix("https://") else {
        return false;
    };
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    let Some(node) = host.strip_suffix(".mangadex.network") else {
        return false;
    };
    host.len() <= 253
        && node.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

fn segments(reply: &Value, expected: u64) -> Result<Vec<Segment>, Failure> {
    let origin = reply["baseUrl"].as_str().ok_or(Failure::Permission)?;
    let review = origin != UPLOADS;
    if review && !assigned(origin) {
        return Err(Failure::Permission);
    }
    let pages = chapters::page_urls(reply, origin).map_err(failure)?;
    if pages.len() as u64 != expected {
        return Err(Failure::Stale);
    }
    Ok(pages
        .into_iter()
        .enumerate()
        .map(|(i, url)| {
            let n = i + 1;
            let mut segment = Segment {
                key: format!("page-{n}"),
                kind: "image".into(),
                tracks: vec![Track::file(
                    &format!("image-{n}"),
                    "image",
                    &format!("Page {n}"),
                    url,
                )],
                ..Segment::default()
            };
            if review {
                segment.metadata.insert(
                    "nextreader.illustrated".into(),
                    MetadataValue {
                        version: 1,
                        values: [("origin".into(), "review".into())].into(),
                    },
                );
            }
            segment
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BOOK: &str = "11111111-1111-4111-8111-111111111111";
    const CHAPTER: &str = "22222222-2222-4222-8222-222222222222";

    #[test]
    fn offline_catalog_is_optional_and_needs_an_edition() {
        assert_eq!(
            MangaDex.capabilities(),
            [
                CONTENT.optional(),
                RESOLVE.optional(),
                ILLUSTRATED.optional(),
                Capability::optional("source.illustrated.language", 1),
            ]
        );
        let mut query = Request {
            work_key: format!("title/{BOOK}/es-la"),
            ..Request::default()
        };
        let page = MangaDex.content(&query).expect("offline");
        assert_eq!(page.work.key, query.work_key);
        assert_eq!(page.work.language.as_deref(), Some("es-la"));
        assert_eq!(
            page.work.metadata["nextreader.illustrated"].values["catalog"],
            "online"
        );
        assert!(page.work.parts.is_empty());
        assert!(page.next_cursor.is_none());
        for suffix in ["?lang=es", "/zz", "/es?lang=es", "/es/es"] {
            query.work_key = format!("title/{BOOK}{suffix}");
            assert!(matches!(
                MangaDex.content(&query),
                Err(Failure::Unsupported)
            ));
        }
        query.work_key = format!("title/{BOOK}");
        assert!(MangaDex.content(&query).is_err());
        assert!(matches!(
            MangaDex.resolve(&query),
            Err(Failure::Unsupported)
        ));
        query.work_key = format!("title/{BOOK}/en");
        for cursor in ["0", "1", "02", "5", "/next"] {
            query.cursor = Some(cursor.into());
            assert!(matches!(
                MangaDex.resolve(&query),
                Err(Failure::InvalidResponse)
            ));
        }
        query.cursor = None;
        query.part_key = Some(format!("chapter/{CHAPTER}?lang=en"));
        assert!(matches!(MangaDex.resolve(&query), Err(Failure::Permission)));
        query.asset_key = Some("image-1".into());
        assert!(matches!(
            MangaDex.resolve(&query),
            Err(Failure::Unsupported)
        ));
    }

    #[test]
    fn only_the_selected_safe_edition_can_request_pages() {
        let mut row = json!({
            "type":"chapter","id":CHAPTER,
            "attributes":{"translatedLanguage":"es","pages":2,"chapter":"4","externalUrl":null},
            "relationships":[{"type":"manga","id":BOOK,"attributes":{"contentRating":"safe"}},
                {"type":"scanlation_group","attributes":{"name":"Luz"}}]
        });
        let item = selected(&row, CHAPTER, BOOK, "es").expect("same book");
        assert_eq!(item.title, "Ch. 4 · Luz");
        assert_eq!(item.key, format!("chapter/{CHAPTER}"));
        assert!(selected(&row, BOOK, BOOK, "es").is_err());
        assert!(selected(&row, CHAPTER, CHAPTER, "es").is_err());
        assert!(selected(&row, CHAPTER, BOOK, "en").is_err());
        row["relationships"][0]["attributes"]["contentRating"] = json!("unknown");
        assert!(selected(&row, CHAPTER, BOOK, "es").is_err());
    }

    #[test]
    fn rotating_nodes_preserve_page_identity_and_require_origin_review() {
        let mut reply = json!({"baseUrl":UPLOADS, "chapter":{
            "hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","data":["01.jpg","02.png"]}});
        let fixed = segments(&reply, 2).expect("static grant");
        assert!(fixed.iter().all(|s| s.metadata.is_empty()));
        assert!(matches!(segments(&reply, 3), Err(Failure::Stale)));
        for node in [
            "https://synthetic-a.mangadex.network",
            "https://synthetic-b.mangadex.network:443",
        ] {
            reply["baseUrl"] = json!(node);
            assert_eq!(chapters::images(&reply), Err(DENIED.into()));
            let pages = segments(&reply, 2).expect("assigned");
            assert_eq!(pages.len(), 2);
            for (page, old) in pages.iter().zip(&fixed) {
                assert_eq!(page.key, old.key);
                assert_eq!(page.tracks[0].key, old.tracks[0].key);
                assert!(!page.tracks[0].download);
                let marker = &page.metadata["nextreader.illustrated"];
                assert_eq!(marker.version, 1);
                assert_eq!(marker.values["origin"], "review");
            }
            assert_eq!(
                pages[1].tracks[0].url,
                Some(format!(
                    "{node}/data/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/02.png"
                ))
            );
        }
        for bad in [
            "http://x.mangadex.network",
            "https://mangadex.network",
            "https://x.mangadex.network.invalid",
            "https://x.mangadex.network:8443",
            "https://x.mangadex.network/",
            "https://x.mangadex.network?query",
            "https://x.mangadex.network#fragment",
            "https://user@x.mangadex.network",
            "https://x..mangadex.network",
            "https://-x.mangadex.network",
            "https://127.0.0.1",
            "https://*.mangadex.network",
        ] {
            reply["baseUrl"] = json!(bad);
            assert!(matches!(segments(&reply, 2), Err(Failure::Permission)));
        }
    }
}
