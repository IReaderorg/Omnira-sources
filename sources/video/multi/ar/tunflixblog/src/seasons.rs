// SPDX-License-Identifier: Apache-2.0
//! Keep source-issued season paths and episode numbers. Never advance a
//! continuation onto a new season list after the original post changes.
use super::{Registration, arabic, literal::Literal, post, series, window::Group};
use omnira_regional_video::web::{self, Result};
use omnira_source_sdk::capabilities::Failure;
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn listed(path: &str, body: &str) -> Result<Group> {
    if !body.contains("allSeriesData") { return Ok(Vec::new()); }
    let mut found = None;
    for section in body.split("<script").skip(1).take(64) {
        let Some((attrs, script)) = section.split_once('>') else { continue };
        let Some((script, _)) = script.split_once("</script>") else { continue };
        if attrs.contains("src=") { continue; }
        for statement in script.split(';') {
            let Some(line) = statement.trim_start().strip_prefix("const") else { continue };
            let Some(rest) = line.trim_start().strip_prefix("allSeriesData") else { continue };
            let mut data = Literal(rest);
            if !data.take("=") { continue; }
            if rest.len() > 128 * 1024 || !data.take("[") {
                return Err(Failure::InvalidResponse);
            }
            let mut count = 0;
            while !data.take("]") {
                count += 1;
                if count > 256 { return Err(Failure::InvalidResponse); }
                let fields = data.object(true).ok_or(Failure::InvalidResponse)?;
                let links = fields.get("links").and_then(Value::as_array)
                    .ok_or(Failure::InvalidResponse)?;
                if links.iter().any(|v| v.as_str().and_then(web::path::<Registration>) == Some(path)) {
                    if found.is_some() { return Err(Failure::Stale); }
                    let title = fields.get("title").and_then(Value::as_str).unwrap_or_default();
                    if arabic::blocked(title) { return Err(Failure::Permission); }
                    let names = fields.get("names").and_then(Value::as_array)
                        .filter(|names| !names.is_empty());
                    if names.is_some_and(|names| names.len() != links.len()) {
                        return Err(Failure::Stale);
                    }
                    let mut paths = BTreeSet::new();
                    let mut numbers = BTreeSet::new();
                    let mut seasons = Vec::new();
                    for (i, link) in links.iter().enumerate() {
                        let local = link.as_str().and_then(web::path::<Registration>)
                            .filter(|p| post(p) && series(p)).ok_or(Failure::Permission)?;
                        let name = names.and_then(|v| v[i].as_str()).unwrap_or_default();
                        if arabic::blocked(name) { return Err(Failure::Permission); }
                        let n = arabic::compatible(
                            arabic::season(local),
                            arabic::season(name).or_else(|| arabic::digits(name)),
                        )?.ok_or(Failure::Unavailable)?;
                        if !paths.insert(local) || !numbers.insert(n) { return Err(Failure::Stale); }
                        seasons.push((n, local.to_owned()));
                    }
                    seasons.sort_by_key(|(n, _)| *n);
                    found = Some(seasons);
                }
                if data.take("]") { break; }
                if !data.take(",") { return Err(Failure::InvalidResponse); }
            }
            if !data.0.trim().is_empty() { return Err(Failure::InvalidResponse); }
        }
    }
    Ok(found.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::{fingerprint, position};

    const FIRST: &str = "2026/12/river-s1.html";
    const SECOND: &str = "2026/12/river-s2.html";

    #[test]
    fn exact_membership_and_cursor_bind_every_season() {
        let body = format!(
            "<script>const allSeriesData = [{{ title:'River', links:['/{SECOND}','/{FIRST}'], names:['2','1'] }}];</script>"
        );
        let group = listed(FIRST, &body).unwrap();
        assert_eq!(group, vec![(1, FIRST.into()), (2, SECOND.into())]);
        let mark = fingerprint(FIRST, &group);
        assert_eq!(position(Some(&format!("{mark}:1:")), &mark), Ok((1, None)));
        let changed = fingerprint(FIRST, &group[..1]);
        assert!(position(Some(&format!("{mark}:1:")), &changed).is_err());
        assert!(listed(FIRST, &body.replace(SECOND, FIRST)).is_err());
        assert!(listed(FIRST, &body.replace("'/2026/12/river-s2.html'", "'https://elsewhere.example.org/river-s2.html'")).is_err());
        assert!(listed(FIRST, &body.replace("'2','1'", "'1','2'")).is_err());
    }
}
