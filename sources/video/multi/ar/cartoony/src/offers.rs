// SPDX-License-Identifier: Apache-2.0
//! Only the response to the selected legacy show + episode pair. Never
//! derive a playlist from a CDN id, follow a link here or retry a different
//! route when this response cannot provide a playable choice.
use crate::{Cartoony, belongs, choices::Choices, id, plain, text, visible};
use omnira_regional_video::web::Result;
use omnira_source_sdk::capabilities::Failure;
use serde_json::Value;
use std::collections::BTreeSet;

const FIELDS: &[&str] = &[
    "streamUrl", "stream_url", "video_url", "file", "direct_url", "directUrl",
    "source_url", "link", "url", "servers", "links", "sources", "qualities", "videos",
];
const CONTAINERS: &[&str] = &["data", "result", "episode", "playback", "payload"];

struct Selected {
    show: u32,
    episode: u32,
    remaining: usize,
    seen: BTreeSet<String>,
    choices: Choices,
}

fn label(record: &Value) -> String {
    let name = ["server", "server_name", "source_name", "label"].into_iter()
        .find_map(|k| text(&record[k],96)).filter(|s| !s.contains(['/', '?', '=', '@']));
    let quality = ["quality", "resolution"].into_iter().find_map(|key| {
        let field = &record[key];
        if let Some(n @ 144..=4320) = field.as_u64() {
            Some(format!("{n}p"))
        } else {
            text(field,32).filter(|s|!s.contains(['/', '?', '=', '@'])).map(str::to_owned)
        }
    });
    [name,quality.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

impl Selected {
    fn visit(&mut self,entry: &Value,depth: u8,owner: bool,inherited: &str) -> Result<()> {
        if entry.is_null() || depth > 3 {return Ok(());}
        self.remaining = self.remaining.checked_sub(1).ok_or(Failure::InvalidResponse)?;
        if let Some(raw) = text(entry,4096) {
            if owner || !raw.starts_with("https://") || raw.contains(['?', '#', '%', '@', '\\'])
                || !self.seen.insert(raw.to_owned())
            {
                return Ok(());
            }
            if self.seen.len() > 64 {return Err(Failure::InvalidResponse);}
            if !self.choices.registered(raw,Some(inherited)) {
                omnira_cartoony_public::add::<Cartoony>(&mut self.choices.direct,raw,Some(inherited))?;
            }
            return Ok(());
        }
        if !entry.is_object() {return Ok(());}
        if !visible(entry) || ["isEncrypted", "requiresSubscription", "requiresPayment", "requiresAuth"]
            .iter().any(|k| !entry[*k].is_null() && entry[*k] != false)
        {
            return if owner {Err(Failure::Permission)} else {Ok(())};
        }
        if !belongs(entry,self.show) || ["episodeId","episode_id"].into_iter()
            .any(|k|entry.get(k).is_some_and(|v|id(v) != Some(self.episode)))
            || owner && entry.get("id").is_some_and(|v|id(v) != Some(self.episode))
        {
            return Err(Failure::Stale);
        }
        let own = label(entry);
        let hint = if own.is_empty() {inherited} else {&own};
        if hint.to_ascii_lowercase().split(|c:char|!c.is_alphanumeric()).any(|s|
            matches!(s,"download"|"premium"|"drm"|"trailer"|"preview"|"adult"|"تنزيل"|"تحميل"|"إعلان"))
        {
            return Ok(());
        }
        for name in FIELDS.iter().chain(CONTAINERS) {
            let Some(child) = entry.get(*name) else {continue};
            let container = CONTAINERS.contains(name);
            if let Some(items) = child.as_array() {
                // An array of episode records is not a list of alternate
                // servers. Only individual playback fields can be repeated.
                if container {continue;}
                if items.len() > 64 {return Err(Failure::InvalidResponse);}
                for item in items {
                    self.visit(item,depth+1,false,hint)?;
                }
            } else {
                self.visit(child,depth+1,container,hint)?;
            }
        }
        Ok(())
    }
}

pub(super) fn parse(body: &str,show: u32,episode: u32) -> Result<Choices> {
    let mut selected = Selected {
        show,episode,remaining:128,seen:BTreeSet::new(),choices:Choices::default(),
    };
    if body.trim().starts_with("https://") {
        selected.visit(&Value::String(body.trim().to_owned()),0,false,"")?;
    } else {
        let root = plain(body)?;
        if !root.is_object() {return Err(Failure::Permission);}
        selected.visit(&root,0,true,"")?;
    }
    Ok(selected.choices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_episode_mismatch_or_restriction_cannot_become_a_mirror() {
        for body in [
            r#"{"episode":{"id":3,"streamUrl":"https://media.example.org/ch.mp4"}}"#,
            r#"{"servers":[{"showId":10,"file":"https://media.example.org/ch.mp4"}]}"#,
        ] {
            assert!(matches!(parse(body,12,2),Err(Failure::Stale)));
        }
        let protected = r#"{"episode":{"id":2,"requiresLogin":true}}"#;
        assert!(matches!(parse(protected,12,2),Err(Failure::Permission)));
    }
}
