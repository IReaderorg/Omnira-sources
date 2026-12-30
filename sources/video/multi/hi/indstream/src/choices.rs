// SPDX-License-Identifier: GPL-3.0-or-later
//! ServerRegistry subset. Built-ins require both IDs. An explicitly approved
//! add-on uses only the IMDb coordinates, never a title match or an ID guess.
use super::{Failure, Page, Request, Result, Value, catalogue::{Work, public}, number, numeric, playback, text};
use omnira_source_sdk::{
    content::{MetadataValue, Track},
    templates::{media::{Edition, season}, playback::load_links},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) enum Provider { Bingr, Vidrift, Atlantic }

impl Provider {
    const ALL: [Self; 3] = [Self::Bingr,Self::Vidrift,Self::Atlantic];

    fn key(self) -> &'static str {
        match self { Self::Bingr => "bingr", Self::Vidrift => "vidrift", Self::Atlantic => "atlantic" }
    }

    pub fn name(self) -> &'static str {
        match self { Self::Bingr => "Bingr", Self::Vidrift => "Vidrift", Self::Atlantic => "Atlantic" }
    }

    pub fn origin(self) -> &'static str {
        match self {
            Self::Bingr => "https://bingr.st",
            Self::Vidrift => "https://embed.vidrift.net",
            Self::Atlantic => "https://stream.hls.lol",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Selection<'a> {
    pub work: Work<'a>,
    pub tmdb: u32,
    pub slot: Option<(u32,u32)>,
}

impl<'a> Selection<'a> {
    fn edition(self) -> Edition<'static> {
        if self.slot.is_none() { Edition::movie() } else { Edition::series() }
    }

    fn key(self) -> String {
        let mut key = format!("{}.{}.{}", self.work.kind,self.work.id,self.tmdb);
        if let Some((s,e)) = self.slot {
            key.push_str(&format!(".{s}.{e}"));
        }
        key
    }

    fn parse(raw: &'a str) -> Result<Self> {
        let mut parts = raw.split('.');
        let kind = parts.next().ok_or(Failure::Permission)?;
        let imdb = parts.next().ok_or(Failure::Permission)?;
        let work = Work::new(kind,imdb)?;
        let tmdb = parts.next().and_then(number).ok_or(Failure::Permission)?;
        let slot = match work.kind {
            "movie" => None,
            "series" => {
                let s = parts.next().and_then(number).filter(|n| *n <= 999_999).ok_or(Failure::Permission)?;
                let e = parts.next().and_then(number).filter(|n| *n <= 999_999).ok_or(Failure::Permission)?;
                Some((s,e))
            }
            _ => return Err(Failure::Permission),
        };
        if parts.next().is_some() { return Err(Failure::Permission); }
        Ok(Self {work, tmdb, slot})
    }
}

fn coordinates(id: &str, row: &Value) -> Option<(u32,u32)> {
    if !public(row) || row.get("type").and_then(Value::as_str).is_some_and(|kind|
        ["trailer","teaser","preview","clip","extra"].iter().any(|s| kind.eq_ignore_ascii_case(s)))
    { return None; }
    let s = numeric(&row["season"]).filter(|n| *n <= 999_999)?;
    let e = numeric(row.get("episode").filter(|v| !v.is_null()).unwrap_or(&row["number"]))
        .filter(|n| *n <= 999_999)?;
    if let Some(raw) = text(&row["id"],64) {
        let actual = raw.replace("%3A",":").replace("%3a",":");
        if actual.contains(':') && actual != format!("{id}:{s}:{e}") { return None; }
    } else if !row["id"].is_null() {
        return None;
    }
    Some((s,e))
}

fn index_rows(req: &Request, work: Work<'_>, row: &Value, services: &[(u8,String)]) -> Result<Page> {
    let tmdb = numeric(&row["moviedb_id"]);
    if tmdb.is_none() && (services.is_empty() || !row["moviedb_id"].is_null()) {
        return Err(Failure::Unavailable);
    }
    let builtins = if tmdb.is_some() { &Provider::ALL[..] } else { &[] };
    let title = text(&row["name"],512).ok_or(Failure::InvalidResponse)?;
    let mut choices = BTreeMap::new();
    if work.kind == "movie" {
        choices.insert(None,title.to_owned());
    } else {
        let entries = row["videos"].as_array().ok_or(Failure::Unavailable)?;
        if entries.len() > 4096 { return Err(Failure::InvalidResponse); }
        for child in entries {
            let Some((s,e)) = coordinates(work.id,child) else { continue };
            let label = text(&child["name"],256).or_else(|| text(&child["title"],256))
                .map(str::to_owned).unwrap_or_else(|| format!("Episode {e}"));
            if choices.insert(Some((s,e)), label).is_some() {
                return Err(Failure::Stale);
            }
        }
    }
    let edition = if work.kind == "movie" { Edition::movie() } else { Edition::series() };
    let mut page: Page = edition.work(&req.work_key,title,vec![]).into();
    let mut after = req.cursor.as_deref();
    for (slot,label) in choices {
        let target = match slot {
            Some((s,e)) => format!("series.{}.{s}.{e}",work.id),
            None => format!("movie.{}",work.id),
        };
        let key = match tmdb {
            Some(tmdb) => Selection { work,tmdb,slot }.key(),
            None => format!("imdb.{target}"),
        };
        if let Some(prev) = after {
            if prev == key { after = None; }
            continue;
        }
        // Always keep all server choices for a part together.
        if page.work.parts.len() == 32 {
            page.next_cursor = page.work.parts.last().map(|p| p.key.clone());
            break;
        }
        let mut tracks = Vec::with_capacity(builtins.len() + services.len());
        for &provider in builtins {
            let name = provider.key();
            let mut track = Track::playback_server(name,"video",provider.name(),
                &format!("builtin.{name}.{key}"))?;
            track.seekable = true;
            tracks.push(track);
        }
        for (number, name) in services {
            let mut track = Track::playback_server(&format!("service-{number}"), "video", name,
                &format!("svc.{number}.{target}"))?;
            track.seekable = true;
            tracks.push(track);
        }
        let segments = vec![edition.segment("main",tracks)];
        let part = if let Some((s,e)) = slot {
            let group = season(&format!("s{s}"), &format!("Season {s}"), Some(s));
            let part = edition.part_in(&group,&key,&label,Some(&e.to_string()),segments);
            if page.work.collections.last().is_none_or(|c| c.key != group.key) {
                page.work.collections.push(group);
            }
            part
        } else {
            edition.part(&key,&label,segments)
        };
        page.work.parts.push(part);
    }
    if after.is_some() || req.cursor.is_some() && page.work.parts.is_empty() {
        return Err(Failure::Stale);
    }
    if page.work.parts.is_empty() { return Err(Failure::Unavailable); }
    for &provider in builtins {
        page.work.metadata.insert(
            format!("omnira.playback.provider.{}",provider.key()),
            MetadataValue {
                version: 1,
                values: BTreeMap::from([("origin".to_string(),provider.origin().to_string())]),
            },
        );
    }
    Ok(page)
}

pub(super) fn index(request: &Request) -> Result<Page> {
    let work = Work::parse(&request.work_key)?;
    let services = omnira_regional_video::services::configured();
    let mut page = index_rows(request, work, &work.load()?, &services)?;
    omnira_regional_video::subtitles::imdb(&mut page.work, work.id)?;
    Ok(page)
}

pub(super) fn selected(request: &Request, handle: &str, key: &str) -> Result<Page> {
    let provider = Provider::ALL.into_iter().find(|p| p.key() == key).ok_or(Failure::Permission)?;
    let raw = handle.strip_prefix(&format!("builtin.{key}.")).ok_or(Failure::Permission)?;
    let choice = Selection::parse(raw)?;
    load_links(request,choice.edition(),provider.name(),|_,_,links| {
        playback::resolve(provider,choice,links)?;
        Ok(None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn identity_and_season_cannot_be_supplied_by_an_unrelated_child() {
        let raw = json!({"name":"River","moviedb_id":42,"videos":[
            {"id":"tt0000001:2:7","season":2,"episode":7},
            {"id":"tt0000002:2:8","season":2,"episode":8},
            {"id":"tt0000001:2:9","season":2,"episode":7},
            {"id":"tt0000001:2:10","season":2,"number":10,"type":"trailer"}
        ]});
        let req = Request { work_key: "series/tt0000001".into(), ..Default::default() };
        let work = Work::parse(&req.work_key).unwrap();
        let page = index_rows(&req,work,&raw,&[]).unwrap();
        assert_eq!(page.work.parts.len(),1);
        assert_eq!(page.work.parts[0].key,"series.tt0000001.42.2.7");
        let tracks = &page.work.parts[0].segments[0].tracks;
        assert!(tracks.iter().all(|t| t.url.is_none() && !t.download && !t.cast));
        assert!(matches!(index_rows(&req,work,&json!({"name":"River"}),&[]),Err(Failure::Unavailable)));
    }

    #[test]
    fn pagination_keeps_one_complete_set_of_choices_per_episode() {
        let items: Vec<_> = (1..=33).rev().map(|n| json!({
            "id": format!("tt0000001:2:{n}"), "season":2, "episode":n
        })).collect();
        let row = json!({"name":"River","moviedb_id":17,"videos":items});
        let services = [(2, "media.test".to_owned())];
        let mut request = Request { work_key: "series/tt0000001".into(), ..Default::default() };
        let work = Work::parse(&request.work_key).expect("series");
        let first = index_rows(&request,work,&row,&services).expect("first page");
        assert_eq!(first.work.parts.len(),32);
        assert_eq!(first.next_cursor.as_deref(),Some("series.tt0000001.17.2.32"));
        request.cursor = first.next_cursor;
        let last = index_rows(&request,work,&row,&services).expect("last page");
        assert!(last.next_cursor.is_none());
        assert_eq!(last.work.parts.len(),1);
        let episode = &last.work.parts[0];
        assert_eq!(episode.number.as_deref(),Some("33"));
        let tracks = &episode.segments[0].tracks;
        assert_eq!(tracks.len(),4);
        assert_eq!(tracks[3].deferred_key.as_deref(),Some("links.v1.svc.2.series.tt0000001.2.33"));
        assert!(tracks.iter().all(|t| t.url.is_none() && !t.download && !t.cast));
        let plain = index_rows(&request,work,&row,&[]).expect("service removed");
        let same = &plain.work.parts[0];
        assert_eq!(same.key,episode.key);
        assert_eq!(same.segments[0].tracks.len(),3);
    }

    #[test]
    fn strictly_typed_requests() {
        for bad in ["series.tt0000001.7.0.1","movie.tt0000001.7.1.1","series.tt0000001.7",
            "series.tt0000001.7.1.1.extra","movie.tt0000001.007"]
        { assert!(Selection::parse(bad).is_err()); }
    }
}
