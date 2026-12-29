// SPDX-License-Identifier: Apache-2.0
//! Translate only registered public link shapes. A file and a server are
//! never exchanged for a similarly named service or another suffix.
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
        let named = matches!(
            self,
            Self::KmCloud | Self::Vidoza | Self::Videzz | Self::KoramaUp | Self::FourShared
        );
        let min = if matches!(self, Self::Vidoza | Self::Videzz) {
            8
        } else {
            4
        };
        (min..=80).contains(&code.len())
            && omnira_regional_video::routing::public_id(code)
            && code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || named && matches!(b, b'_' | b'-'))
            && !matches!(
                code.to_ascii_lowercase().as_str(),
                "login"
                    | "logout"
                    | "register"
                    | "premium"
                    | "payment"
                    | "auth"
                    | "oauth"
                    | "password"
                    | "settings"
                    | "account"
                    | "admin"
                    | "dashboard"
                    | "signin"
                    | "session"
                    | "profile"
                    | "download"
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
                .into_iter()
                .find_map(|prefix| path.strip_prefix(prefix))?,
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
        let id = || {
            key.strip_prefix("public1.")
                .filter(|s| self.valid(s))
                .ok_or(Failure::Permission)
        };
        Ok(match self {
            Self::SendNow => format!("{origin}/{}", id()?),
            Self::VikingFile => format!("{origin}/f/{}", id()?),
            Self::KmCloud => format!("{origin}/s/{}", id()?),
            Self::FourShared => format!("{origin}/web/embed/file/{}", id()?),
            Self::Vidoza | Self::Videzz if key.starts_with("relay1.") => {
                let page = omnira_regional_video::routing::relay_page(origin, key)?;
                self.code(&page).ok_or(Failure::Permission)?;
                if page.starts_with(&format!("{origin}/embed-")) && page.ends_with(".html") {
                    return Err(Failure::Permission);
                }
                page
            }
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
        let identity = if self == Self::KoramaUp {
            key.as_str()
        } else {
            id
        };
        let mut track = Track::extracted(
            &format!("{}-{identity}", label.to_ascii_lowercase()),
            "video",
            label,
            self.source(),
            &key,
        )
        .map_err(|_| Failure::InvalidResponse)?;
        track.server = Some(label.into());
        track.seekable = true;
        Ok(track)
    }
}

/// Standard Cloudstream loadExtractor routes from a visible player control.
/// Keep provider-specific allowlists separate. This does not expand the
/// KMMovies, KMCloud or named-only service registries.
pub fn public_player_origin(url: &str) -> bool {
    url.starts_with("https://sendvid.com/")
        || url.starts_with("https://csst.online/")
        || omnira_regional_video::players::registered(url).is_some()
        || [Service::Vidoza, Service::Videzz].into_iter().any(|site| {
            url.strip_prefix(site.origin())
                .is_some_and(|path| path.starts_with('/'))
        })
}

/// No HTTP, no search by title and no fuzzy alias. The caller must already
/// have selected this particular item. The host separately reviews the file.
pub fn public_player(url: &str) -> Option<Track> {
    use omnira_regional_video::{players, routing};
    if let Some(site) = players::registered(url) {
        return site.proposed(url).ok();
    }
    let site = [Service::Vidoza, Service::Videzz]
        .into_iter()
        .find(|s| s.code(url).is_some())?;
    let offer = site.proposed(url).ok()?;
    let asset = offer.deferred_key.as_deref()?.rsplit('/').next()?;
    if site.page(asset).ok()? == url {
        return Some(offer);
    }
    // EgyDead explicitly normalizes a Vidoza ID to its embed form. The
    // general ExtractorApi instead consumes precisely the published URL.
    let raw = routing::relay_link(site.origin(), url)?;
    if site.page(&raw).ok()? != url {
        return None;
    }
    let label = site.label();
    let mut exact = Track::extracted(
        &format!("{}-{raw}", label.to_ascii_lowercase()),
        "video",
        label,
        site.source(),
        &raw,
    )
    .ok()?;
    exact.server = Some(label.into());
    exact.seekable = true;
    Some(exact)
}

/// Cloudstream e873fe0c, ExtractorApi.kt:1084, Sendvid.getUrl.
/// The installed Sendvid guest supports series only. Do not submit a movie
/// or anime as a series to make an incompatible installed service available.
pub fn public_player_for(
    url: &str,
    edition: omnira_source_sdk::templates::media::Edition<'_>,
) -> Option<Track> {
    if !matches!(edition.work_kind, "movie" | "series" | "anime") || edition.primary != "video" {
        return None;
    }
    // SecvideoOnline.kt's CsstOnline registration is already owned by
    // the Ukrainian anime extractor. Keep its "csst" route, never try
    // either of the other sites on that package's manifest.
    if let Some(path) = url.strip_prefix("https://csst.online/") {
        let id = path.strip_prefix("embed/")?;
        if edition.work_kind != "anime" || !omnira_regional_video::routing::public_id(id) {
            return None;
        }
        let mut option = Track::extracted(
            &format!("csst-{id}"),
            "video",
            "CSST",
            "org.omnira.uk.csst",
            &format!("csst.{id}"),
        )
        .ok()?;
        option.server = Some("CSST".into());
        option.seekable = true;
        return Some(option);
    }
    let Some(path) = url.strip_prefix("https://sendvid.com/") else {
        return public_player(url);
    };
    if edition.work_kind != "series" {
        return None;
    }
    let (kind, id) = if let Some(id) = path.strip_prefix("embed/") {
        ("e", id)
    } else if let Some(id) = path.strip_suffix(".html") {
        ("h", id)
    } else {
        ("p", path)
    };
    if !omnira_regional_video::routing::public_id(id) {
        return None;
    }
    omnira_regional_video::web::route(path).ok()?;
    let mut track = Track::extracted(
        &format!("sendvid-{kind}-{id}"),
        "video",
        "Sendvid",
        "org.omnira.es.sendvid",
        &format!("{kind}.{id}"),
    )
    .ok()?;
    track.server = Some("Sendvid".into());
    track.seekable = true;
    Some(track)
}

pub fn km_route(url: &str) -> Option<Service> {
    [Service::SendNow, Service::VikingFile, Service::KmCloud]
        .into_iter()
        .find(|site| site.code(url).is_some())
}

/// The public file hosts explicitly registered by Multi2. A proposal
/// never contacts the listed origin using the KMCloud or catalog grant.
pub fn km_file(url: &str) -> Option<Track> {
    use omnira_regional_video::routing;
    // HubCDN is a separate Multi2 server. Never substitute HubCloud Club.
    if let Some(key) = routing::relay_link("https://hubcdn.club", url) {
        return routing::by_origin(
            &format!("hubcdn-{key}"),
            "HubCDN",
            "https://hubcdn.club",
            &key,
        )
        .ok();
    }
    // Multi2 registers just these two literal paths on the primary site.
    // The installed file-page registry owns its separate mirror list.
    const MULTI: &str = "https://multicloudlinks.com";
    if let Some(path) = url
        .strip_prefix(MULTI)
        .and_then(|tail| tail.strip_prefix('/'))
    {
        let (scope, id) = path.split_once('/')?;
        if !matches!(scope, "view" | "watch") || !routing::public_id(id) {
            return None;
        }
        let asset = format!("cloud1.{scope}.{id}");
        return routing::by_origin(&format!("multi-{asset}"), "MultiCloud", MULTI, &asset).ok();
    }
    let (origin, server, label, asset) = [
        ("https://hubcloud.mov", "hubmov", "HubCloud"),
        ("https://hubcloud.cx", "hubcx", "HubCloud"),
        ("https://hubcloud.in", "hubin", "HubCloud"),
        ("https://hubcloud.foo", "hubfoo", "HubCloud"),
        ("https://gdflix.vip", "gdvip", "GDFlix"),
    ]
    .into_iter()
    .find_map(|(origin, code, label)| {
        Some((origin, code, label, routing::file_link(origin, url)?))
    })?;
    routing::by_origin(&format!("{server}-{asset}"), label, origin, &asset).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_csst_uses_only_the_existing_ukrainian_anime_item() {
        use omnira_source_sdk::templates::media::Edition;
        let url = "https://csst.online/embed/Quiet009";
        assert!(public_player_origin(url));
        assert!(public_player(url).is_none());
        assert!(public_player_for(url, Edition::movie()).is_none());
        assert!(public_player_for(url, Edition::series()).is_none());
        let proposed = public_player_for(url, Edition::anime()).expect("anime item");
        assert_eq!(
            proposed.deferred_key.as_deref(),
            Some("extract/org.omnira.uk.csst/csst.Quiet009")
        );
        assert!(public_player_for("https://csst.online/Quiet009", Edition::anime()).is_none());
        assert!(!public_player_origin("https://monstro.site/embed/Quiet009"));
    }

    #[test]
    fn sendvid_preserves_its_existing_series_scope_and_file_shape() {
        use omnira_source_sdk::templates::media::Edition;
        for (path, key) in [
            ("Quiet009", "p.Quiet009"),
            ("embed/Quiet009", "e.Quiet009"),
            ("embed-Quiet009.html", "h.embed-Quiet009"),
        ] {
            let url = format!("https://sendvid.com/{path}");
            assert!(public_player_origin(&url));
            assert!(public_player(&url).is_none());
            for other in [Edition::anime(), Edition::movie()] {
                assert!(public_player_for(&url, other).is_none());
            }
            let option = public_player_for(&url, Edition::series()).expect("series item");
            assert_eq!(
                option.deferred_key,
                Some(format!("extract/org.omnira.es.sendvid/{key}"))
            );
            assert!(option.url.is_none() && !option.cast && !option.download);
        }
        for path in [
            "login",
            "embed/Quiet009.html",
            "Quiet009?q=1",
            "Quiet009/other",
            "wp-admin",
        ] {
            let url = format!("https://sendvid.com/{path}");
            assert!(public_player_for(&url, Edition::series()).is_none());
        }
        assert!(!public_player_origin(
            "https://sendvid.com.example.org/Quiet009"
        ));
        assert!(!public_player_origin(
            "https://goodstream.one/embed-Quiet009.html"
        ));
        assert!(public_player_origin(
            "https://goodstream.uno/embed-Quiet009.html"
        ));
    }

    #[test]
    fn exact_cloudstream_frames_and_named_handoffs_do_not_rewrite_each_other() {
        let url = "https://vidoza.net/River009";
        let offer = public_player(url).expect("exact player");
        assert_eq!(
            offer.deferred_key.as_deref(),
            Some("extract/org.omnira.en.vidozapublic/relay1.p.River009")
        );
        assert_eq!(
            Service::Vidoza
                .page("relay1.p.River009")
                .expect("listed page"),
            url
        );
        assert_eq!(
            Service::Vidoza
                .page("public1.River009")
                .expect("named embed"),
            "https://vidoza.net/embed-River009.html"
        );
        let alias = "https://desustream.me/odvip/Quiet09";
        assert!(public_player_origin(alias));
        assert!(public_player(alias).is_some());
        assert!(km_route(alias).is_none() && km_file(alias).is_none());
        assert!(public_player("https://bigwarp.io/login").is_none());
        assert!(public_player("https://bigwarp.io.invalid/Quiet09").is_none());
    }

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
        assert!(
            site.proposed("https://koramaup.com.invalid/River09")
                .is_err()
        );
    }

    #[test]
    fn multi2_keeps_the_primary_cloud_site_and_exact_item_scope() {
        for scope in ["view", "watch"] {
            let url = format!("https://multicloudlinks.com/{scope}/River09");
            let track = km_file(&url).expect("listed Multi2 file page");
            assert_eq!(
                track.deferred_key,
                Some(format!(
                    "extract/host/multicloudlinks.com/cloud1.{scope}.River09"
                ))
            );
            assert!(track.url.is_none() && !track.cast && !track.download);
        }
        for url in [
            "https://multicloudlinks.cc/view/River09",
            "https://new3.multicloudlinks.com/view/River09",
            "https://multicloudlinks.com.invalid/view/River09",
            "https://multicloudlinks.com/other/River09",
            "https://multicloudlinks.com/watch/login",
            "https://multicloudlinks.com/view/River09?go=1",
            "https://multicloudlinks.com/watch/River09/extra",
        ] {
            assert!(km_file(url).is_none());
        }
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
            let t = site
                .proposed(&url)
                .expect("registered public file proposal");
            let key = t
                .deferred_key
                .as_deref()
                .expect("deferred file reference")
                .rsplit('/')
                .next()
                .expect("opaque file key");
            assert_eq!(site.page(key).expect("original public file page"), url);
            assert!(t.url.is_none() && !t.cast && !t.download);
            for bad in [
                format!("{url}?s=1"),
                format!("{url}/next"),
                url.replace("https:", "http:"),
            ] {
                assert!(site.proposed(&bad).is_err());
            }
        }
        for site in [Service::Vidoza, Service::Videzz] {
            let origin = site.origin();
            for suffix in [
                "Quiet009",
                "Quiet009.html",
                "embed-Quiet009",
                "embed-Quiet009.html",
            ] {
                let url = format!("{origin}/{suffix}");
                assert_eq!(site.code(&url), Some("Quiet009"));
                assert_eq!(
                    site.page("public1.Quiet009").expect("public embed"),
                    format!("{origin}/embed-Quiet009.html")
                );
            }
            let other = if site == Service::Vidoza {
                Service::Videzz
            } else {
                Service::Vidoza
            };
            assert!(site.code(&format!("{}/Quiet009", other.origin())).is_none());
            assert!(site.page("public1.wp-login").is_err());
            for invalid in [
                "wp-login",
                "embed-Quiet009.html?query",
                "Quiet009.html/more",
                "embed-Quiet009.mov",
                "premium-file",
                "embed-Quiet009#private",
            ] {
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
