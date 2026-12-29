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
            Self::FourShared => "4Shared",
        }
    }

    fn valid(self, code: &str) -> bool {
        let named = matches!(self, Self::KmCloud | Self::Vidoza | Self::Videzz | Self::FourShared);
        let min = if matches!(self, Self::Vidoza | Self::Videzz) { 8 } else { 4 };
        (min..=80).contains(&code.len())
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
            Self::FourShared => ["/web/embed/file/", "/video/", "/file/", "/s/"]
                .into_iter().find_map(|prefix| path.strip_prefix(prefix))?,
            Self::Vidoza | Self::Videzz => path.strip_prefix("/embed-")?.strip_suffix(".html")?,
        };
        self.valid(code).then_some(code)
    }

    pub fn page(self, key: &str) -> Result<String, Failure> {
        let id = key.strip_prefix("public1.").filter(|s| self.valid(s)).ok_or(Failure::Permission)?;
        let origin = self.origin();
        Ok(match self {
            Self::SendNow => format!("{origin}/{id}"),
            Self::VikingFile => format!("{origin}/f/{id}"),
            Self::KmCloud => format!("{origin}/s/{id}"),
            Self::FourShared => format!("{origin}/web/embed/file/{id}"),
            Self::Vidoza | Self::Videzz => format!("{origin}/embed-{id}.html"),
        })
    }

    pub fn proposed(self, url: &str) -> Result<Track, Failure> {
        let id = self.code(url).ok_or(Failure::Permission)?;
        let key = format!("public1.{id}");
        let label = self.label();
        let mut track = Track::extracted(
            &format!("{}-{id}", label.to_ascii_lowercase()), "video", label, self.source(), &key,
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
