use super::*;
use nextreader_source_sdk::{
    ExtendedSource,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Segment, Track, Work},
};

fn failure(message: String) -> Failure {
    match message.as_str() {
        DENIED => Failure::Permission,
        INVALID => Failure::InvalidResponse,
        "source.stale" => Failure::Stale,
        "source.unavailable" | "source.limit" => Failure::Unavailable,
        "source.rate_limited" => Failure::RateLimited,
        _ => Failure::Network,
    }
}

fn book(q: &Request) -> Result<String, Failure> {
    if q.cursor.is_some()
        || q.asset_key.is_some()
        || !q
            .work_key
            .strip_prefix("feeds/sss/comicseries/")
            .is_some_and(valid_id)
    {
        return Err(Failure::Unsupported);
    }
    Ok(format!("{SITE}/{}", q.work_key))
}

impl ExtendedSource for Taddy {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.optional(),
            RESOLVE.optional(),
            ILLUSTRATED.optional(),
        ]
    }
    fn content(&self, q: &Request) -> Result<Page, Failure> {
        book(q)?;
        if q.part_key.is_some() {
            return Err(Failure::Unsupported);
        }
        Ok(Work::illustrated_catalog(&q.work_key, "comic", "Taddy Ink").into())
    }
    fn resolve(&self, q: &Request) -> Result<Page, Failure> {
        let key = book(q)?;
        if q.part_key.as_deref().is_some_and(|key| !valid_id(key)) {
            return Err(Failure::Permission);
        }
        let feed = Series::fetch(&key).map_err(failure)?;
        let mut work = Work {
            key: q.work_key.clone(),
            kind: "comic".into(),
            title: feed.name.clone(),
            ..Work::default()
        };
        if let Some(id) = &q.part_key {
            let item = feed.issue(id).map_err(failure)?;
            let mut part = chapter(item);
            for (i, url) in item.pages().map_err(failure)?.into_iter().enumerate() {
                let n = i + 1;
                part.segments.push(Segment {
                    key: format!("page-{n}"),
                    kind: "image".into(),
                    tracks: vec![Track::file(
                        &format!("image-{n}"),
                        "image",
                        &format!("Page {n}"),
                        url,
                    )],
                    ..Segment::default()
                });
            }
            work.parts.push(part);
        } else {
            if feed.issues.is_empty() {
                return Err(Failure::Unavailable);
            }
            work.parts = feed.issues.iter().map(chapter).collect();
        }
        Ok(work.into())
    }
}

fn chapter(item: &series::Issue) -> Part {
    Part {
        key: item.identifier.clone(),
        kind: "chapter".into(),
        title: item.name.clone(),
        ..Part::default()
    }
}
