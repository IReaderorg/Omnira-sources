// SPDX-License-Identifier: Apache-2.0
//! AnimeDay's listed DeveloperPro item. Do not use this for a general
//! workers.dev host, an embedded destination or an arbitrary query.
use crate::{routing, web::Result};
use omnira_source_sdk::{capabilities::Failure, content::Track};

pub const ORIGIN: &str = "https://test-stream.developer-pro.workers.dev";
pub const LABEL: &str = "CloudWorker";
pub const SERVICE: &str = "org.omnira.en.developerproworker";

pub fn item(url: &str) -> Option<&str> {
    let id = url.strip_prefix(ORIGIN)?.strip_prefix("/get-links?id=")?;
    routing::public_id(id).then_some(id)
}

pub fn page(asset: &str) -> Result<String> {
    let id = asset
        .strip_prefix("worker1.")
        .filter(|v| routing::public_id(v))
        .ok_or(Failure::Permission)?;
    Ok(format!("{ORIGIN}/get-links?id={id}"))
}

/// Call only for this explicit AnimeDay choice. No URL is carried across
/// the provider boundary. A compatible host must review the extractor.
pub fn proposed(url: &str) -> Option<Track> {
    let id = item(url)?;
    let mut track = Track::extracted(
        &format!("worker-{id}"),
        "video",
        LABEL,
        SERVICE,
        &format!("worker1.{id}"),
    )
    .ok()?;
    track.server = Some(LABEL.into());
    track.seekable = true;
    Some(track)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_proxy_or_authority_can_be_stored_in_an_item_key() {
        let url = format!("{ORIGIN}/get-links?id=River_009");
        let option = proposed(&url).expect("listed item");
        assert!(option.url.is_none() && !option.download && !option.cast);
        assert_eq!(
            option.deferred_key,
            Some(format!("extract/{SERVICE}/worker1.River_009"))
        );
        assert_eq!(page("worker1.River_009").expect("fixed URL"), url);
        for bad in [
            url.replace("test-stream", "other"),
            url.replace("?id=", "?url="),
            url.replace("/get-links", "/video"),
            format!("{url}&extra=x"),
            url.replace("River_009", "private"),
            format!("{url}#more"),
            format!("{url}%3A"),
            format!("{url}/x"),
        ] {
            assert!(proposed(&bad).is_none());
        }
        for key in [
            "worker1.profile/next",
            "worker1.abc.html",
            "worker1./a",
            "worker1.login",
            "https://other.example.org/",
            "worker1.River_009&redirect",
        ] {
            assert!(page(key).is_err());
        }
    }
}
