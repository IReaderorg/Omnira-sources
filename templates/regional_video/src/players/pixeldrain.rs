// SPDX-License-Identifier: Apache-2.0
//! PixelDrain also hosts archives, lists and ordinary documents. A public
//! item alone is not evidence of a video. Accept only an explicitly typed
//! MP4 or WebM control. Never assume a resolution or forward a referrer.
use crate::{media, routing, web::Result};
use omnira_source_sdk::{capabilities::Failure, content::Track};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Com,
    Dev,
}

pub fn registered(url: &str) -> Option<Site> {
    [Site::Com, Site::Dev].into_iter().find(|site| {
        url.strip_prefix(site.origin())
            .is_some_and(|tail| tail.starts_with('/'))
    })
}

impl Site {
    pub const fn origin(self) -> &'static str {
        match self {
            Self::Com => "https://pixeldrain.com",
            Self::Dev => "https://pixeldrain.dev",
        }
    }

    pub const fn source(self) -> &'static str {
        match self {
            Self::Com => "org.omnira.en.pixeldraincom",
            Self::Dev => "org.omnira.en.pixeldraindev",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Com => "PixelDrain",
            Self::Dev => "PixelDrain Dev",
        }
    }

    fn item(self, url: &str) -> Option<&str> {
        let path = url.strip_prefix(self.origin())?;
        let id = path.strip_prefix("/u/").or_else(|| {
            if self == Self::Com {
                path.strip_prefix("/api/file/")
            } else {
                None
            }
        })?;
        routing::public_id(id).then_some(id)
    }

    pub fn proposed(self, url: &str, mime: &str) -> Option<Track> {
        let id = self.item(url)?;
        let kind = if mime.eq_ignore_ascii_case("video/mp4") {
            "mp4"
        } else if mime.eq_ignore_ascii_case("video/webm") {
            "webm"
        } else {
            return None;
        };
        let asset = format!("pd1.{kind}.{id}");
        let prefix = if self == Self::Com { "pdcom" } else { "pddev" };
        let mut proposal = Track::extracted(
            &format!("{prefix}-{asset}"),
            "video",
            self.label(),
            self.source(),
            &asset,
        )
        .ok()?;
        proposal.server = Some(self.label().to_owned());
        proposal.seekable = true;
        Some(proposal)
    }

    pub fn file(self, asset: &str) -> Result<Track> {
        let (kind, id) = asset
            .strip_prefix("pd1.")
            .and_then(|s| s.split_once('.'))
            .ok_or(Failure::Permission)?;
        if !matches!(kind, "mp4" | "webm") || !routing::public_id(id) {
            return Err(Failure::Permission);
        }
        let url = format!("{}/api/file/{id}?download", self.origin());
        let mut file = media::video(&url, Some(kind), self.label(), None, None, None, "item")
            .ok_or(Failure::InvalidResponse)?;
        file.seekable = true;
        Ok(file)
    }
}

/// Multi2's .dev subclass builds a different .com destination. Do not
/// inherit a grant for the other domain or silently substitute its item.
pub fn multi2(url: &str, mime: Option<&str>) -> Option<Track> {
    Site::Com.proposed(url, mime?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_destinations_remain_on_the_selected_origin() {
        for host in [Site::Com, Site::Dev] {
            let url = format!("{}/u/River_09", host.origin());
            let choice = host.proposed(&url, "video/mp4").expect("typed single file");
            let opaque = choice
                .deferred_key
                .as_deref()
                .and_then(|key| key.rsplit_once('/'))
                .expect("extractor asset")
                .1;
            assert_eq!(opaque, "pd1.mp4.River_09");
            assert!(choice.url.is_none() && !choice.download && !choice.cast);
            let file = host.file(opaque).expect("selected file");
            assert_eq!(
                file.url.expect("media URL"),
                format!("{}/api/file/River_09?download", host.origin())
            );
            assert_eq!(file.format.as_deref(), Some("mp4"));
            assert!(file.seekable && !file.cast && !file.download && !file.adaptive);
            assert!(file.height.is_none());
        }
        assert!(multi2("https://pixeldrain.dev/u/River_09", Some("video/webm")).is_none());
        assert!(
            multi2(
                "https://pixeldrain.com/api/file/River_09",
                Some("video/webm")
            )
            .is_some()
        );
    }

    #[test]
    fn lists_wrappers_and_unknown_media_do_not_become_videos() {
        for path in [
            "/l/River_09",
            "/u/private",
            "/u/River_09?x=1",
            "/u/River_09/Next",
            "/u/account",
            ".invalid/u/River_09",
            "/u/River_09.zip",
        ] {
            let url = format!("https://pixeldrain.com{path}");
            assert!(multi2(&url, Some("video/mp4")).is_none());
        }
        for mime in [
            None,
            Some("application/octet-stream"),
            Some("image/png"),
            Some("1080p"),
        ] {
            assert!(multi2("https://pixeldrain.com/u/River09", mime).is_none());
        }
    }
}
