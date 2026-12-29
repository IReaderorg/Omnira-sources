// SPDX-License-Identifier: Apache-2.0
//! Translate only registered public link shapes. A file and a server are
//! never exchanged for a similarly named service or another suffix.
#[path = "../../multicloudlinks_com/src/reference.rs"]
pub mod multicloud;

use omnira_source_sdk::{capabilities::Failure, content::Track};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Service {
    SendNow,
    VikingFile,
    KmCloud,
    Vidoza,
    Videzz,
    KoramaUp,
    FourShared,
}

impl Service {
    pub fn origin(self) -> &'static str {
        match self {
            Self::SendNow => "https://send.now",
            Self::VikingFile => "https://vikingfile.com",
            Self::KmCloud => "https://one.kmcloud.lol",
            Self::Vidoza => "https://vidoza.net",
            Self::Videzz => "https://videzz.net",
            Self::KoramaUp => "https://koramaup.com",
            Self::FourShared => "https://www.4shared.com",
        }
    }

    pub fn source(self) -> &'static str {
        match self {
            Self::SendNow => "org.omnira.en.sendnowpublic",
            Self::VikingFile => "org.omnira.en.vikingfilepublic",
            Self::KmCloud => "org.omnira.en.kmcloudpublic",
            Self::Vidoza => "org.omnira.en.vidozapublic",
            Self::Videzz => "org.omnira.en.videzzpublic",
            Self::KoramaUp => "org.omnira.en.koramauppublic",
            Self::FourShared => "org.omnira.en.foursharedpublic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SendNow => "SendNow",
            Self::VikingFile => "VikingFile",
            Self::KmCloud => "KMCloud",
            Self::Vidoza => "Vidoza",
            Self::Videzz => "Videzz",
            Self::KoramaUp => "KoramaUp",
            Self::FourShared => "4Shared",
        }
    }

    fn valid(self, code: &str) -> bool {
        let named = matches!(self, Self::KmCloud | Self::Vidoza | Self::Videzz | Self::KoramaUp | Self::FourShared);
        let min = if matches!(self, Self::Vidoza | Self::Videzz) { 8 } else { 4 };
        (min..=80).contains(&code.len())
            && omnira_regional_video::routing::public_id(code)
            && code.bytes().all(|b| b.is_ascii_alphanumeric() || named && matches!(b, b'_' | b'-'))
            && !matches!(
                code.to_ascii_lowercase().as_str(), "login" | "logout" | "register" | "premium"
                    | "payment" | "auth" | "oauth" | "password" | "settings" | "account"
                    | "admin" | "dashboard" | "signin" | "session" | "profile" | "download"
            )
    }

    pub fn code(self, url: &str) -> Option<&str> {
        let path = url.strip_prefix(self.origin())?;
        let code = match self {
            Self::SendNow => path.strip_prefix('/')?,
            Self::VikingFile => path.strip_prefix("/f/")?,
            Self::KmCloud => path.strip_prefix("/s/")?,
            Self::KoramaUp => {
                omnira_regional_video::routing::relay_link(self.origin(), url)?;
                let tail = path.trim_end_matches('/').rsplit('/').next()?;
                tail.strip_suffix(".html").unwrap_or(tail)
            }
            Self::FourShared => ["/web/embed/file/", "/video/", "/file/", "/s/"]
                .into_iter().find_map(|prefix| path.strip_prefix(prefix))?,
            Self::Vidoza | Self::Videzz => {
                // Both the item link and an embed link carry the same
                // public ID. Never try a sibling site if this one fails.
                let part = path.strip_prefix('/')?;
                let stem = part.strip_suffix(".html").unwrap_or(part);
                stem.strip_prefix("embed-").unwrap_or(stem)
            }
        };
        self.valid(code).then_some(code)
    }

    pub fn page(self, key: &str) -> Result<String, Failure> {
        let origin = self.origin();
        let id = || key.strip_prefix("public1.")
            .filter(|s| self.valid(s)).ok_or(Failure::Permission);
        Ok(match self {
            Self::SendNow => format!("{origin}/{}", id()?),
            Self::VikingFile => format!("{origin}/f/{}", id()?),
            Self::KmCloud => format!("{origin}/s/{}", id()?),
            Self::FourShared => format!("{origin}/web/embed/file/{}", id()?),
            Self::Vidoza | Self::Videzz => format!("{origin}/embed-{}.html", id()?),
            Self::KoramaUp => {
                let page = omnira_regional_video::routing::relay_page(origin, key)?;
                self.code(&page).ok_or(Failure::Permission)?;
                page
            }
        })
    }

    pub fn proposed(self, url: &str) -> Result<Track, Failure> {
        let id = self.code(url).ok_or(Failure::Permission)?;
        let key = if self == Self::KoramaUp {
            omnira_regional_video::routing::relay_link(self.origin(), url)
                .ok_or(Failure::Permission)?
        } else {
            format!("public1.{id}")
        };
        let label = self.label();
        let identity = if self == Self::KoramaUp { key.as_str() } else { id };
        let mut track = Track::extracted(
            &format!("{}-{identity}", label.to_ascii_lowercase()), "video", label, self.source(), &key,
        ).map_err(|_| Failure::InvalidResponse)?;
        track.server = Some(label.into());
        track.seekable = true;
        Ok(track)
    }
}

pub fn km_route(url: &str) -> Option<Service> {
    [Service::SendNow, Service::VikingFile, Service::KmCloud]
        .into_iter().find(|site| site.code(url).is_some())
}

/// The public file hosts explicitly registered by Multi2. A proposal
/// never contacts the listed origin using the KMCloud or catalog grant.
pub fn km_file(url: &str) -> Option<Track> {
    use omnira_regional_video::routing;
    // Multi2 registers this specific origin. The other MultiCloud
    // installations belong to different upstream plugins.
    let site = multicloud::MULTICLOUD[0];
    if let Some(asset) = multicloud::cloud_link(site, url) {
        return routing::by_origin(&format!("multi-{asset}"), "MultiCloud", site, &asset).ok();
    }
    let (origin, server, label, asset) = [
        ("https://hubcloud.mov", "hubmov", "HubCloud"),
        ("https://hubcloud.cx", "hubcx", "HubCloud"),
        ("https://hubcloud.in", "hubin", "HubCloud"),
        ("https://hubcloud.foo", "hubfoo", "HubCloud"),
        ("https://gdflix.vip", "gdvip", "GDFlix"),
    ].into_iter().find_map(|(origin, code, label)| {
        Some((origin, code, label, routing::file_link(origin, url)?))
    })?;
    routing::by_origin(&format!("{server}-{asset}"), label, origin, &asset).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn koramaup_handoff_preserves_the_literal_page_instead_of_inventing_an_embed() {
        let site = Service::KoramaUp;
        for path in ["River09", "River09/", "River09.html", "file/River09"] {
            let url = format!("{}/{path}", site.origin());
            let proposed = site.proposed(&url).expect("published page");
            let reference = proposed.deferred_key.expect("selected file key");
            let key = reference.rsplit('/').next().expect("opaque value");
            assert_eq!(site.page(key).expect("exact URL"), url);
            assert!(proposed.url.is_none() && !proposed.download && !proposed.cast);
        }
        assert!(site.page("public1.River09").is_err());
        assert!(site.proposed("https://koramaup.com/login").is_err());
        assert!(site.proposed("https://koramaup.com.invalid/River09").is_err());
    }

    #[test]
    fn explicit_inputs_do_not_choose_another_service_or_mutate_the_public_id() {
        for (site, path) in [
            (Service::SendNow, "/Quiet09"),
            (Service::VikingFile, "/f/Quiet09"),
            (Service::KmCloud, "/s/Quiet09"),
            (Service::Videzz, "/embed-Quiet009.html"),
            (Service::Vidoza, "/embed-Quiet009.html"),
            (Service::FourShared, "/web/embed/file/Quiet_09"),
        ] {
            let url = format!("{}{path}", site.origin());
            let t = site.proposed(&url).unwrap();
            let key = t.deferred_key.as_deref().unwrap().rsplit('/').next().unwrap();
            assert_eq!(site.page(key).unwrap(), url);
            assert!(t.url.is_none() && !t.cast && !t.download);
            for bad in [format!("{url}?s=1"), format!("{url}/next"), url.replace("https:", "http:")] {
                assert!(site.proposed(&bad).is_err());
            }
        }
        for site in [Service::Vidoza, Service::Videzz] {
            let origin = site.origin();
            for suffix in ["Quiet009", "Quiet009.html", "embed-Quiet009", "embed-Quiet009.html"] {
                let url = format!("{origin}/{suffix}");
                assert_eq!(site.code(&url), Some("Quiet009"));
                assert_eq!(site.page("public1.Quiet009").expect("public embed"),
                    format!("{origin}/embed-Quiet009.html"));
            }
            let other = if site == Service::Vidoza { Service::Videzz } else { Service::Vidoza };
            assert!(site.code(&format!("{}/Quiet009", other.origin())).is_none());
            assert!(site.page("public1.wp-login").is_err());
            for invalid in ["wp-login", "embed-Quiet009.html?query", "Quiet009.html/more",
                "embed-Quiet009.mov", "premium-file", "embed-Quiet009#private"]
            {
                assert!(site.code(&format!("{origin}/{invalid}")).is_none());
            }
        }
        for kind in ["video", "file", "s"] {
            let svc = Service::FourShared;
            let page = format!("{}/{kind}/Quiet_09", svc.origin());
            assert_eq!(svc.code(&page), Some("Quiet_09"));
            assert!(svc.code(&format!("{page}/private")).is_none());
            assert!(svc.code(&format!("{page}?ignored=1")).is_none());
        }
        assert!(km_route("https://send.now.invalid/Quiet09").is_none());
        assert!(km_route("https://send.now/logout").is_none());
        assert!(km_route("https://vikingfile.com/f/%2e%2e").is_none());
        assert!(km_route("https://one.kmcloud.lol/go/Quiet09/other").is_none());
        assert!(km_route("https://videzz.net/embed-Quiet009.html").is_none());
    }
}
