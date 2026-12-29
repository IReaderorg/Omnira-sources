// SPDX-License-Identifier: GPL-3.0-or-later
use super::{SITE, transport};
use europe_video::{Fail, Result, decode};
use omnira_cloud_video::renditions;
use omnira_source_sdk::{host::request::Request, templates::playback::Links};
use serde::Deserialize;
use serde_json::{Value, json};
use video_listings::{Exchange, Selection};

pub(super) const EXCHANGE: Exchange = Exchange {
    bootstrap: "/token?realm=de",
    field: "data.attributes.token",
    submit: "/playback/v3/videoPlaybackInfo",
};

/// Only the primary block's episode id or the matching film's videoId can
/// identify a video. Slugs, series ids and ordinal numbers never substitute.
pub(super) fn video_id(item: Selection<'_>) -> Option<&str> {
    let prefix = if item.episode { "episode-" } else { "film-" };
    let id = item.part_key.strip_prefix(prefix)?;
    // Other catalog identifiers remain available as display-only rows.
    if id.starts_with('0') || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    id.parse::<u64>().ok().map(|_| id)
}

fn requests(id: &str) -> Result<(Request, Request)> {
    let bootstrap = Request::get(format!("{SITE}{}", EXCHANGE.bootstrap));
    let submit = Request::new("POST", format!("{SITE}{}", EXCHANGE.submit))
        .json(&json!({
            "videoId": id,
            "deviceInfo": {
                "adBlocker": false, "drmSupported": false,
                "hdrCapabilities": ["SDR"], "hwDecodingCapabilities": [],
                "soundCapabilities": ["STEREO"]
            },
            "visteriaProperties": {}
        }))
        .map_err(|_| Fail::InvalidResponse)?;
    Ok((bootstrap, submit))
}

pub(super) fn resolve(item: Selection<'_>, links: &mut Links) -> Result<()> {
    exchange(item, links, transport::send)
}

fn exchange(
    item: Selection<'_>,
    links: &mut Links,
    mut send: impl FnMut(&Request, usize) -> Result<String>,
) -> Result<()> {
    let id = video_id(item).ok_or(Fail::Permission)?;
    let (bootstrap, submit) = requests(id)?;
    // The host alone extracts and consumes the binding. An ordinary HTTP
    // response must never be parsed for credentials or used for a retry.
    if send(&bootstrap, 64)?.trim() != "{}" {
        return Err(Fail::Permission);
    }
    proposals(id, &send(&submit, 512 * 1024)?, links)
}

#[derive(Deserialize)]
struct Playback {
    data: Data,
    #[serde(flatten)]
    extra: Value,
}

#[derive(Deserialize)]
struct Data {
    attributes: Attributes,
    #[serde(flatten)]
    extra: Value,
}

#[derive(Deserialize)]
struct Attributes {
    streaming: Vec<Stream>,
    #[serde(flatten)]
    extra: Value,
}

#[derive(Deserialize)]
struct Stream {
    protection: Option<Protection>,
    #[serde(flatten)]
    media: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Protection {
    drm_enabled: Option<bool>,
    clearkey_enabled: Option<bool>,
    #[serde(flatten)]
    extra: Value,
}

impl Protection {
    fn clear(&self) -> bool {
        self.drm_enabled == Some(false)
            && self.clearkey_enabled == Some(false)
            && self
                .extra
                .as_object()
                .is_some_and(|fields| fields.is_empty())
    }
}

fn access(fields: &Value, id: &str) -> Result<()> {
    for (name, value) in fields.as_object().ok_or(Fail::InvalidResponse)? {
        if name.eq_ignore_ascii_case("videoId") && value.as_str() != Some(id) {
            return Err(Fail::Stale);
        }
        if matches!(name.to_ascii_lowercase().as_str(), "available" | "isavailable" | "playable" | "canplay")
            && value == false
        {
            return Err(Fail::Unavailable);
        }
        if value.is_null() || value == false {
            continue;
        }
        match name.to_ascii_lowercase().as_str() {
            "subscription"
            | "subscriptionrequired"
            | "requiressubscription"
            | "premium"
            | "ispremium"
            | "paid"
            | "paywall" => return Err(Fail::Subscription),
            "geoblocked" | "regionblocked" | "isgeoblocked" => return Err(Fail::Region),
            "protection"
            | "protected"
            | "isprotected"
            | "clearkeyenabled"
            | "drmenabled"
            | "isencrypted"
            | "requiresauthentication"
            | "authenticationrequired"
            | "loginrequired"
            | "isdrmprotected"
            | "encrypted"
            | "ispreview"
            | "istrailer"
            | "locked"
            | "islocked" => return Err(Fail::Permission),
            "errors" if value.as_array().is_some_and(Vec::is_empty) => {}
            "error" | "errors" => return Err(Fail::Unavailable),
            _ => {}
        }
    }
    if !renditions::direct(fields) {
        return Err(Fail::Permission);
    }
    Ok(())
}

fn proposals(id: &str, body: &str, links: &mut Links) -> Result<()> {
    let response: Playback = decode(body)?;
    let data = response.data;
    for fields in [&response.extra, &data.extra, &data.attributes.extra] {
        access(fields, id)?;
    }
    if data.extra.get("id").is_some_and(|v| v.as_str() != Some(id)) {
        return Err(Fail::Stale);
    }
    let streams = data.attributes.streaming;
    if streams.len() > 128 {
        return Err(Fail::InvalidResponse);
    }
    let mut clear = Vec::new();
    let mut failure = Fail::Unavailable;
    for stream in streams {
        let mut media = stream.media;
        if let Err(reason) = access(&media, id) {
            failure = reason;
            continue;
        }
        if !stream.protection.is_some_and(|flags| flags.clear()) {
            failure = Fail::Permission;
            continue;
        }
        let kind = media["type"].as_str().unwrap_or_default();
        if !["hls", "dash", "mp4", "webm"]
            .iter()
            .any(|t| kind.eq_ignore_ascii_case(t))
        {
            continue;
        }
        // Project only the reviewed video. No implicit subtitle, alternative
        // URL or third-party resource can inherit this row's protection flags.
        media
            .as_object_mut()
            .ok_or(Fail::InvalidResponse)?
            .retain(|key, _| {
                matches!(
                    key.as_str(),
                    "type"
                        | "url"
                        | "width"
                        | "height"
                        | "bitrate"
                        | "resolution"
                        | "quality"
                        | "expiresAt"
                        | "expires_at"
                        | "seekable"
                )
            });
        clear.push(media);
    }
    if clear.is_empty() {
        return Err(failure);
    }
    renditions::proposals(&clear, &[], links)
}

#[cfg(test)]
mod tests;
