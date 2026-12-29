// SPDX-License-Identifier: GPL-3.0-or-later
//! Public file-page routes for the CSX-compatible extractor contracts.
//! Registry entries identify a candidate for review, never an HTTP grant.
use omnira_regional_video::{routing, web::Result};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use std::hash::{DefaultHasher, Hasher};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Hub,
    File,
    Drive,
    Redirect,
}

#[derive(Clone, Copy)]
pub struct Site {
    pub family: Family,
    pub origin: &'static str,
    pub name: &'static str,
    pub source: &'static str,
}

// Each listed origin has its own independently reviewed draft. There is
// no suffix matching, DNS substitution, latest-domain feed or mirror scan.
const HOSTS: &[(&str, &str)] = &[
    ("https://hubcloud.mov", "HubCloud"),
    ("https://vcloud.fit", "VCloud"),
    ("https://gdflix.io", "GDFlix"),
    ("https://gdlink.dev", "GDLink"),
    ("https://driveleech.net", "DriveLeech"),
    ("https://fastdlserver.cfd", "FastDLServer"),
    ("https://hubcloud.ist", "HubCloud"),
    ("https://hubcloud.ink", "HubCloud"),
    ("https://hubcloud.pw", "HubCloud"),
    ("https://hubcloud.dad", "HubCloud"),
    ("https://hubcloud.club", "HubCloud"),
    ("https://hubcloud.one", "HubCloud"),
    ("https://hubcloud.cx", "HubCloud"),
    ("https://hubcloud.in", "HubCloud"),
    ("https://hubcloud.foo", "HubCloud"),
    ("https://vcloud.beer", "VCloud"),
    ("https://vcloud.lol", "VCloud"),
    ("https://gdflix.cfd", "GDFlix"),
    ("https://gdflix.dev", "GDFlix"),
    ("https://gdflix.vip", "GDFlix"),
    ("https://gdflix.dad", "GDFlix"),
    ("https://new1.gdflix.io", "GDFlix"),
    ("https://new2.gdflix.io", "GDFlix"),
    ("https://new3.gdflix.io", "GDFlix"),
    ("https://new4.gdflix.io", "GDFlix"),
    ("https://new9.gdflix.io", "GDFlix"),
    ("https://new10.gdflix.io", "GDFlix"),
    ("https://new2.gdflix.cfd", "GDFlix"),
    ("https://new3.gdflix.cfd", "GDFlix"),
    ("https://new4.gdflix.cfd", "GDFlix"),
    ("https://driveleech.pro", "DriveLeech"),
];

fn allowed(id: &str) -> bool {
    (3..=96).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && id.bytes().any(|b| b.is_ascii_alphanumeric())
        && !id.to_ascii_lowercase().split(['-', '_']).any(|part| matches!(
            part,
            "private" | "premium" | "locked" | "paid" | "login" | "logout" | "registration"
                | "register" | "access" | "secret" | "session" | "account" | "auth" | "oauth"
                | "user" | "admin" | "password" | "token" | "invite" | "billing" | "trial"
                | "xxx" | "adult" | "explicit" | "nsfw" | "trailer" | "preview" | "teaser"
                | "sample" | "drm" | "encrypted" | "license"
        ))
}

fn file(prefix: &str, id: &str) -> bool {
    matches!(prefix, "file" | "video" | "d" | "drive") && allowed(id)
}

pub fn identity(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(url.as_bytes());
    format!("{:016x}", hasher.finish())
}

impl Site {
    pub fn page(self, key: &str) -> Result<String> {
        let (prefix, id) = key.strip_prefix("csx1.").and_then(|v| v.split_once('.'))
            .filter(|(prefix, id)| file(prefix, id)).ok_or(Failure::Permission)?;
        Ok(format!("{}/{prefix}/{id}", self.origin))
    }
}

/// Match an exact public page and preserve the entire file ID. The separate
/// consumer must perform no HTTP here. Call only for one selected server.
pub fn proposed(url: &str) -> Option<Track> {
    let (origin, label, path) = HOSTS.iter().find_map(|&(origin, label)| {
        Some((origin, label, url.strip_prefix(origin)?.strip_prefix('/')?))
    })?;
    let (prefix, id) = path.split_once('/')?;
    if !file(prefix, id) {
        return None;
    }
    let key = format!("file-{}", identity(url));
    routing::by_origin(&key, label, origin, &format!("csx1.{prefix}.{id}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_allowed_shape_retains_the_entire_origin_and_id() {
        for &(origin, name) in HOSTS {
            let site = Site { family: Family::Hub, origin, name, source: "example" };
            for kind in ["file", "video", "drive", "d"] {
                let key = format!("csx1.{kind}.River_09-A");
                let url = site.page(&key).expect("public file");
                let track = proposed(&url).expect("exact installed service reference");
                assert_eq!(track.deferred_key, Some(format!("extract/host/{}/{key}", &origin[8..])));
                assert!(track.url.is_none() && track.seekable && !track.download && !track.cast);
            }
        }
    }

    #[test]
    fn no_origin_hint_credentials_other_path_or_suffix_in_file_id() {
        let site = Site { family: Family::Hub, origin: HOSTS[0].0, name: "HubCloud", source: "test" };
        for key in ["csx1.video.ab", "csx1.video.xyz.zz", "csx1.d...","csx1.d.login",
            "csx1.movie.Quiet", "csx1.drive.Quiet/extra", "csx1.file.Quiet%2fother",
            "csx1.video.Quiet?x", "links.v1.builtin.hubcloud", "csx1.video.adult-clip"]
        {
            assert!(site.page(key).is_err());
        }
        for url in ["http://hubcloud.mov/file/River09", "https://hubcloud.mov.invalid/drive/River09",
            "https://hubcloud.mov:443/video/River09", "https://other.gdflix.io/video/River09",
            "https://gdflix.io/video/River09#clip", "https://hubcloud.mov/video/River09?q=1",
            "https://hubcloud.mov/login/River09", "https://hubcloud.mov/video/River09/extra"]
        {
            assert!(proposed(url).is_none());
        }
    }
}
