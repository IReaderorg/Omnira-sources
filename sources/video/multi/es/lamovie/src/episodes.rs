// SPDX-License-Identifier: GPL-3.0-or-later
//! Re-read the selected season page before resolving a mutable player.
//! Player IDs are never inferred from the show ID or episode position.
use super::{
    Fail, Kind, LaMovie, Page, Request, Result, Site, Value, detail, id, number, public, request,
    title, work,
};
use omnira_cloud_video::{
    factory::{Index, Server},
    identity::{Episode, Ids},
};
use std::collections::{BTreeMap, BTreeSet};

type Episodes = BTreeMap<u32, (u32, String)>;

fn entries(data: &Value, show: u32, season: u32) -> Result<Episodes> {
    if data.get("postId").is_some_and(|v| id(v) != Some(show)) {
        return Err(Fail::Stale);
    }
    let rows = data["posts"]
        .as_array()
        .filter(|v| v.len() <= 200)
        .ok_or(Fail::InvalidResponse)?;
    let mut result = Episodes::new();
    let mut assigned = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    for row in rows {
        let Some(item) = id(&row["_id"]).filter(|n| *n != show) else {
            continue;
        };
        let Some(no) = id(&row["episode_number"]).filter(|v| *v <= 999999) else {
            continue;
        };
        if !public(row)
            || id(&row["season_number"]) != Some(season)
            || row.get("show_id").is_some_and(|v| id(v) != Some(show))
        {
            continue;
        }
        let name = match row.get("title") {
            None | Some(Value::Null) => format!("Episodio {no}"),
            Some(_) => {
                let Some(s) = title(row) else { continue };
                s.into()
            }
        };
        if let Some(old) = assigned.insert(item, no)
            && old != no
        {
            ambiguous.extend([old, no]);
        }
        if let Some((old, _)) = result.insert(no, (item, name))
            && old != item
        {
            ambiguous.insert(no);
        }
    }
    result.retain(|n, _| !ambiguous.contains(n));
    Ok(result)
}

fn season_page(show: u32, season: u32, page: u32) -> Result<Value> {
    if !(1..=999999).contains(&season) || !(1..=1000).contains(&page) {
        return Err(Fail::Permission);
    }
    let data = request(&format!(
        "single/episodes/list?_id={show}&season={season}&page={page}&postsPerPage=200"
    ))?;
    if data
        .get("pagination")
        .is_some_and(|p| !p.is_null() && id(&p["current_page"]) != Some(page))
    {
        return Err(Fail::Stale);
    }
    Ok(data)
}

fn cursor(data: &Value, show: u32, season: u32, page: u32) -> Option<String> {
    if id(&data["pagination"]["last_page"]).is_some_and(|n| n > page) && page < 1000 {
        return Some(format!("{show}.{season}.{}", page + 1));
    }
    let next = data["seasons"]
        .as_array()?
        .iter()
        .take(1000)
        .filter_map(|v| id(v).or_else(|| number(v.as_str()?)))
        .filter(|n| *n > season && *n <= 999999)
        .min()?;
    Some(format!("{show}.{next}.1"))
}

fn server(payload: &str) -> Server<'_> {
    Server {
        provider: "lamovie",
        label: LaMovie::NAME,
        origin: LaMovie::BASE,
        payload,
    }
}

pub(super) fn index(req: &Request) -> Result<Page> {
    let path = &req.work_key;
    let (_, kind, slug) = work(path)?;
    let (show, post) = detail(path)?;
    let name = title(&post).ok_or(Fail::InvalidResponse)?;
    let mut index = Index::new(path, name, kind, &Ids::default())?;
    if kind == Kind::Movie {
        if req.cursor.is_some() {
            return Err(Fail::Stale);
        }
        index.push(
            "movie",
            name,
            Episode::Movie,
            &[server(&format!("{show}.{slug}"))],
        )?;
        return index.finish(None);
    }
    let (season, page) = if let Some(c) = req.cursor.as_deref() {
        let mut parts = c.split('.');
        if parts.next().and_then(number) != Some(show) {
            return Err(Fail::Stale);
        }
        let s = parts.next().and_then(number).ok_or(Fail::Stale)?;
        let p = parts.next().and_then(number).ok_or(Fail::Stale)?;
        if parts.next().is_some() || (s, p) == (1, 1) {
            return Err(Fail::Stale);
        }
        (s, p)
    } else {
        (1, 1)
    };
    let data = season_page(show, season, page)?;
    for (episode, (item, title)) in entries(&data, show, season)? {
        let key = format!("episode-{item}");
        let payload = format!("{show}.{season}.{page}.{episode}.{item}");
        index.push(
            &key,
            &title,
            Episode::Season { season, episode },
            &[server(&payload)],
        )?;
    }
    index.finish(cursor(&data, show, season, page))
}

pub(super) fn revalidate(kind: Kind, payload: &str) -> Result<u32> {
    let mut parts = payload.split('.');
    let show = parts.next().and_then(number).ok_or(Fail::Permission)?;
    if kind == Kind::Movie {
        let slug = parts.next().ok_or(Fail::Permission)?;
        if parts.next().is_some() {
            return Err(Fail::Permission);
        }
        let (id, _) = detail(&format!("peliculas/{slug}"))?;
        return (id == show).then_some(show).ok_or(Fail::Stale);
    }
    let season = parts.next().and_then(number).ok_or(Fail::Permission)?;
    let page = parts.next().and_then(number).ok_or(Fail::Permission)?;
    let episode = parts.next().and_then(number).ok_or(Fail::Permission)?;
    let item = parts.next().and_then(number).ok_or(Fail::Permission)?;
    if parts.next().is_some() || item == show || episode > 999999 {
        return Err(Fail::Permission);
    }
    let data = season_page(show, season, page)?;
    let items = entries(&data, show, season)?;
    (items.get(&episode).is_some_and(|(id, _)| *id == item))
        .then_some(item)
        .ok_or(Fail::Stale)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn season_pages_keep_only_unambiguous_bound_public_ids() {
        let data = serde_json::json!({"seasons":["4","2","1","3"],"posts":[
            {"_id":1,"episode_number":1,"season_number":1},
            {"_id":3,"episode_number":2,"season_number":1},
            {"_id":4,"episode_number":2,"season_number":1},
            {"_id":5,"episode_number":3,"season_number":1},
            {"_id":5,"episode_number":4,"season_number":1},
            {"_id":6,"episode_number":5,"season_number":2},
            {"_id":7,"episode_number":6,"season_number":1,"locked":true},
            {"_id":8,"episode_number":7,"season_number":1,"show_id":10}
        ]});
        let items = entries(&data, 99, 1).expect("one eligible episode");
        assert_eq!(items.len(), 1);
        assert_eq!(items[&1].0, 1);
        assert_eq!(cursor(&data, 99, 1, 1).as_deref(), Some("99.2.1"));
        assert_eq!(cursor(&data, 99, 4, 1), None);
    }
}
