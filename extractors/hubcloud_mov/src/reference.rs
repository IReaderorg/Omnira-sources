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
    HubDrive,
    HbLinks,
    HowBlogs,
    GoFlix,
    MultiCloud,
}

impl Family {
    pub fn relay(self) -> bool {
        matches!(
            self,
            Self::HubDrive | Self::HbLinks | Self::HowBlogs | Self::GoFlix
        )
    }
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

const RELAYS: &[(&str, &str)] = &[
    ("https://hubdrive.pics", "HubDrive"),
    ("https://hubcdn.club", "HubCDN"),
    ("https://hblinks.lol", "HBLinks"),
    ("https://howblogs.xyz", "HowBlogs"),
    ("https://goflix.sbs", "GoFlix"),
];

// This reference module is also included directly from CineStream and
// standalone article guests. Never depend on their crate-level module names.
#[path = "../../multicloudlinks_com/src/reference.rs"]
mod cloud_pages;
pub use cloud_pages::{MULTICLOUD, cloud_link};

pub fn identity(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(url.as_bytes());
    format!("{:016x}", hasher.finish())
}

impl Site {
    pub fn page(self, key: &str) -> Result<String> {
        if self.family == Family::MultiCloud {
            let (scope, id) = key
                .strip_prefix("cloud1.")
                .and_then(|v| v.split_once('.'))
                .ok_or(Failure::Permission)?;
            let page = format!("{}/{scope}/{id}", self.origin);
            if cloud_link(self.origin, &page).as_deref() != Some(key) {
                return Err(Failure::Permission);
            }
            return Ok(page);
        }
        if self.family.relay() || self.origin == "https://hubcdn.club" {
            return routing::relay_page(self.origin, key);
        }
        let (prefix, id) = key
            .strip_prefix("csx1.")
            .and_then(|v| v.split_once('.'))
            .ok_or(Failure::Permission)?;
        let page = format!("{}/{prefix}/{id}", self.origin);
        if routing::file_link(self.origin, &page).as_deref() != Some(key) {
            return Err(Failure::Permission);
        }
        Ok(page)
    }
}

/// Match an exact public page and preserve the entire file ID. The separate
/// consumer must perform no HTTP here. Call only for one selected server.
pub fn proposed(url: &str) -> Option<Track> {
    let (origin, label, asset) = HOSTS
        .iter()
        .find_map(|&(origin, label)| Some((origin, label, routing::file_link(origin, url)?)))
        .or_else(|| {
            RELAYS.iter().find_map(|&(origin, label)| {
                Some((origin, label, routing::relay_link(origin, url)?))
            })
        })
        .or_else(|| {
            MULTICLOUD
                .iter()
                .find_map(|&origin| Some((origin, "MultiCloud", cloud_link(origin, url)?)))
        })?;
    let key = format!("file-{}", identity(url));
    routing::by_origin(&key, label, origin, &asset).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_allowed_shape_retains_the_entire_origin_and_id() {
        for &(origin, name) in HOSTS {
            let site = Site {
                family: Family::Hub,
                origin,
                name,
                source: "example",
            };
            for kind in ["file", "video", "drive", "d"] {
                let key = format!("csx1.{kind}.River_09-A");
                let url = site.page(&key).expect("public file");
                let track = proposed(&url).expect("exact installed service reference");
                assert_eq!(
                    track.deferred_key,
                    Some(format!("extract/host/{}/{key}", &origin[8..]))
                );
                assert!(track.url.is_none() && track.seekable && !track.download && !track.cast);
            }
        }
    }

    #[test]
    fn a_view_or_watch_link_cannot_open_another_cloud_endpoint() {
        for &origin in MULTICLOUD {
            let site = Site {
                family: Family::MultiCloud,
                origin,
                name: "Cloud",
                source: "test",
            };
            assert_eq!(
                site.page("cloud1.view.River_09").expect("public item"),
                format!("{origin}/view/River_09")
            );
            assert_eq!(
                site.page("cloud1.watch.River_09").is_ok(),
                origin == MULTICLOUD[0]
            );
            for key in [
                "cloud1.view.login",
                "cloud1.watch.River09?x",
                "cloud1.api.River09",
                "cloud1.view.River09.more",
                "relay1.p.River09",
                "csx1.drive.River09",
            ] {
                assert!(site.page(key).is_err());
            }
        }
    }

    #[test]
    fn relay_key_has_no_authority_to_choose_a_page_on_another_file_service() {
        for &(origin, name) in RELAYS {
            let site = Site {
                family: Family::HbLinks,
                origin,
                name,
                source: "example",
            };
            for (shape, tail) in [("d", "/"), ("p", ""), ("h", ".html")] {
                let key = format!("relay1.{shape}.River09");
                let url = site.page(&key).expect("public item");
                assert_eq!(url, format!("{origin}/River09{tail}"));
                let offer = proposed(&url).expect("relay");
                assert_eq!(
                    offer.deferred_key,
                    Some(format!("extract/host/{}/{key}", &origin[8..]))
                );
                let file = Site {
                    family: Family::File,
                    origin: HOSTS[2].0,
                    ..site
                };
                assert!(file.page(&key).is_err());
            }
            for key in [
                "relay1.j.River09",
                "relay1.p.secret",
                "relay1.d.login",
                "relay1.p.River09/next",
                "relay1.h.River09.js",
                "relay1.d.%2f",
            ] {
                assert!(site.page(key).is_err());
            }
        }
    }

    #[test]
    fn no_origin_hint_credentials_other_path_or_suffix_in_file_id() {
        let site = Site {
            family: Family::Hub,
            origin: HOSTS[0].0,
            name: "HubCloud",
            source: "test",
        };
        for key in [
            "csx1.video.ab",
            "csx1.video.xyz.zz",
            "csx1.d...",
            "csx1.d.login",
            "csx1.movie.Quiet",
            "csx1.drive.Quiet/extra",
            "csx1.file.Quiet%2fother",
            "csx1.video.Quiet?x",
            "links.v1.builtin.hubcloud",
            "csx1.video.adult-clip",
        ] {
            assert!(site.page(key).is_err());
        }
        for url in [
            "http://hubcloud.mov/file/River09",
            "https://hubcloud.mov.invalid/drive/River09",
            "https://hubcloud.mov:443/video/River09",
            "https://other.gdflix.io/video/River09",
            "https://gdflix.io/video/River09#clip",
            "https://hubcloud.mov/video/River09?q=1",
            "https://hubcloud.mov/login/River09",
            "https://hubcloud.mov/video/River09/extra",
        ] {
            assert!(proposed(url).is_none());
        }
    }
}
