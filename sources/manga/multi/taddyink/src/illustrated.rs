use super::*;
use nextreader_source_sdk::{
    ExtendedSource,
    capabilities::{CONTENT, Capability, Failure, ILLUSTRATED, RESOLVE},
    content::{Page, Part, Request, Work},
    templates::media::Edition,
};

fn failure(message: String) -> Failure {
    match message.as_str() {
        DENIED => Failure::Permission,
        INVALID => Failure::InvalidResponse,
        "source.verification" => Failure::Verification,
        "source.removed" => Failure::Removed,
        "source.stale" => Failure::Stale,
        "source.unavailable" | "source.limit" => Failure::Unavailable,
        "source.rate_limited" => Failure::RateLimited,
        _ => Failure::Network,
    }
}

fn book(q: &Request) -> Result<String, Failure> {
    if q.asset_key.is_some()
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
        if q.part_key.is_some() || q.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        Ok(Work::illustrated_catalog(&q.work_key, "comic", "Taddy Ink").into())
    }
    fn resolve(&self, q: &Request) -> Result<Page, Failure> {
        let key = book(q)?;
        if q.part_key.as_deref().is_some_and(|key| !valid_id(key)) {
            return Err(Failure::Permission);
        }
        if let Some(cursor) = &q.cursor
            && (q.part_key.is_some() || !valid_id(cursor))
        {
            return Err(Failure::Unsupported);
        }
        let feed = Series::fetch(&key).map_err(failure)?;
        let language = feed.language();
        let mut work = Work {
            key: q.work_key.clone(),
            kind: "comic".into(),
            title: feed.name.clone(),
            language: language.map(str::to_owned),
            ..Work::default()
        };
        if let Some(id) = &q.part_key {
            let item = feed.issue(id).map_err(failure)?;
            let mut part = chapter(item, language);
            part.segments = Edition::manga().numbered_images(0, item.pages().map_err(failure)?)?;
            work.parts.push(part);
            return Ok(work.into());
        }
        // A reviewed index permits four replies. Resume after the actual
        // preceding issue, never by indexing an untrusted numeric offset.
        if feed.issues.is_empty() || feed.issues.len() > 4 * ISSUES_PER_PAGE {
            return Err(Failure::Unavailable);
        }
        let start = match &q.cursor {
            None => 0,
            Some(id) => feed
                .issues
                .iter()
                .position(|i| i.identifier == *id)
                .map(|i| i + 1)
                .filter(|i| *i < feed.issues.len() && *i % ISSUES_PER_PAGE == 0)
                .ok_or(Failure::Stale)?,
        };
        let end = (start + ISSUES_PER_PAGE).min(feed.issues.len());
        work.parts = feed.issues[start..end]
            .iter()
            .map(|i| chapter(i, language))
            .collect();
        let next_cursor =
            (end < feed.issues.len()).then(|| feed.issues[end - 1].identifier.clone());
        Ok(Page { work, next_cursor })
    }
}

fn chapter(item: &series::Issue, language: Option<&str>) -> Part {
    Part {
        key: item.identifier.clone(),
        kind: "chapter".into(),
        title: item.name.clone(),
        language: language.map(str::to_owned),
        ..Part::default()
    }
}
