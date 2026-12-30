// SPDX-License-Identifier: Apache-2.0
//! Public, exact player identities. Called only for a literal link from
//! the already selected item. No navigation or permission is performed here.
pub mod cloud_worker;
mod gupload;
mod html;
pub mod lists;
mod literal;
pub mod moviehab;
pub mod pixeldrain;
mod renditions;
mod single;
pub mod uservideo;
mod yourupload;
pub use literal::Layout;
pub use renditions::{page_scope, tracks};

/// An isolated, successful first visit may supply same-site navigation
/// context only for extractors which explicitly opt in.
pub const CONTEXT: omnira_source_sdk::capabilities::Feature =
    omnira_source_sdk::capabilities::Feature::new("host.extractor_context", 1);

const PUBLIC_SCRIPT: &str = concat!(
    "script:not([src]):not([nonce]):not([hidden]):not([data-drm]):not([data-key])",
    ":not([data-headers]):not([data-cookie]):not([data-token]):not([data-license])",
    ":not([data-locked]):not([data-premium]):not([data-protected]):not([data-private])"
);

fn declarations(body: &str) -> Result<Vec<crate::web::Row>> {
    crate::web::rows(body, PUBLIC_SCRIPT, &[("", "")], 64)
}

/// Visible text may supply episode, quality and audio hints. Never forward
/// control text as a URL, an identifier or an access instruction.
pub fn public_hint(label: &str) -> bool {
    label.len() <= 512 && !renditions::blocked(label)
}

use crate::{routing, web::Result};
use omnira_source_sdk::{capabilities::Failure, content::Track};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Player {
    pub origin: &'static str,
    pub name: &'static str,
    pub id: &'static str,
    tag: &'static str,
}

macro_rules! players {
    ($( $symbol:ident, $host:literal, $tag:literal, $name:literal; )+) => {
        $(pub const $symbol: Player = Player {
            origin: concat!("https://", $host),
            name: $name,
            id: concat!("org.omnira.en.", $tag),
            tag: $tag,
        };)+

        pub const PUBLIC: &[Player] = &[$($symbol,)+];
    };
}

// Cloudstream e873fe0c, utils/ExtractorApi.kt and extractors/JWPlayer.kt,
// GoodstreamExtractor.kt. Goodstream.uno is not Goodstream.one.
// No fuzzy domain matching, fallback mirrors, redirects or referer rewriting.
players! {
    JWPLAYER, "www.jwplayer.com", "jwplayerpublic", "JW Player";
    MEOWNIME, "meownime.ltd", "meownimeltd", "Meownime";
    DESUSTREAM, "desustream.me", "desustreamme", "DesuStream";
    VIDNEST, "vidnest.io", "vidnestio", "Vidnest";
    BIGWARP_IO, "bigwarp.io", "bigwarpio", "Bigwarp IO";
    BIGWARP_ART, "bigwarp.art", "bigwarpart", "Bigwarp Art";
    BGWP, "bgwp.cc", "bgwpcc", "Bigwarp CC";
    GOODSTREAM_UNO, "goodstream.uno", "goodstreamuno", "Goodstream UNO";
    KRAKENFILES, "krakenfiles.com", "krakenfiles", "Krakenfiles";
    USERSCLOUD, "userscloud.com", "userscloud", "Userscloud";
    HUBU, "hubu.cloud", "hubucloud", "Hubu";
    GUPLOAD, "gupload.xyz", "gupload", "GUpload";
    USERVIDEO, "uservideo.xyz", "uservideo", "Uservideo";
    YOURUPLOAD, "www.yourupload.com", "yourupload", "Yourupload";
    SEEN, "seen.st", "seenst", "Seen";
    VIDS, "vids.st", "vidsst", "Vids";
    EMTURBOVID, "emturbovid.com", "emturbovid", "Emturbovid";
    TAU_VIDEO, "tau-video.xyz", "tauvideo", "TauVideo";
    VOXZER, "player.voxzer.org", "voxzer", "Voxzer";
    STREAMCASH, "streamcash.to", "streamcash", "Streamcash";
    MOVIEHAB, "play.moviehab.com", "moviehabcom", "Moviehab";
    MOVIEHAB_ASIA, "play.moviehab.asia", "moviehabasia", "Moviehab Asia";
    WIBUFILE, "wibufile.com", "wibufile", "Wibufile";
    SECVIDEO, "secvideo1.online", "secvideo1", "Secvideo1";
    FSST, "fsst.online", "fsstonline", "FsstOnline";
    DSST, "dsst.online", "dsstonline", "DsstOnline";
}

/// KMCloud's selected file page may expose an ordinary single JWPlayer
/// declaration in place of HTML5 media. Accept only complete literal options,
/// never scan HTML for URLs or execute surrounding statements.
pub fn kmcloud_tracks(
    origin: &str,
    scope: crate::episode::Coordinates,
    title: &str,
    body: &str,
) -> Result<(Vec<Track>, crate::episode::Coordinates)> {
    use crate::{episode, media, web};

    if !body.contains("jwplayer(") && !body.contains("var jwplayerOptions") {
        return Ok((Vec::new(), scope));
    }
    let selected = episode::merge(scope, page_scope(body)?).ok_or(Failure::Stale)?;
    let mut found = None;
    let scripts = declarations(body)?;
    for row in &scripts {
        let Some(script) = web::field(row, 0).filter(|s| {
            s.starts_with("jwplayer(")
                || s.split_once('=')
                    .is_some_and(|(name, _)| name.trim() == "var jwplayerOptions")
        }) else {
            continue;
        };
        let mut options = match literal::parse(script, Layout::Goodstream) {
            Err(Failure::Unavailable) => continue,
            other => other?,
        };
        options.fallback_height = media::quality(title);
        options.captions.retain(|row| {
            row.text("file")
                .is_some_and(|link| link.starts_with("https://") || link.starts_with('/'))
        });
        if found.replace(options).is_some() {
            return Err(Failure::Unavailable);
        }
    }
    let Some(options) = found else {
        return Ok((Vec::new(), scope));
    };
    renditions::collect_scoped(origin, "KMCloud", Layout::Goodstream, selected, options)
}

/// CineStream and MovieFox explicitly register this relay. It is not
/// a generic player. Use MODIPLAY.proposed(url) only at that named handoff.
pub const MODIPLAY: Player = Player {
    origin: "https://rozgarlelo.modiplay.xyz",
    name: "Modiplay",
    id: "org.omnira.en.modiplay",
    tag: "modiplay",
};

impl Player {
    fn prefix(self, value: &str) -> Option<&'static str> {
        if self == VOXZER {
            return (value == "view").then_some("view");
        }
        if self == DESUSTREAM {
            return match value {
                "odchan" => Some("odchan"),
                "arcg" => Some("arcg"),
                "odvip" => Some("odvip"),
                "desudrive" => Some("desudrive"),
                _ => None,
            };
        }
        if self == KRAKENFILES {
            return (value == "embed-video").then_some("embed-video");
        }
        match value {
            "item" => Some(""),
            "embed" => Some("embed"),
            "e" => Some("e"),
            "v" => Some("v"),
            "players" if self == JWPLAYER => Some("players"),
            _ => None,
        }
    }

    pub fn asset(self, url: &str) -> Option<String> {
        let path = url.strip_prefix(self.origin)?.strip_prefix('/')?;
        if path.len() > 126
            || self == VOXZER && !path.starts_with("view/")
            || [VOXZER, TAU_VIDEO].contains(&self)
                && !path.rsplit('/').next().is_some_and(routing::public_id)
        {
            return None;
        }
        if self == KRAKENFILES {
            // Krakenfiles.getUrl explicitly resolves both the selected
            // view and embed-video controls to the same item's embed.
            let id = if let Some(id) = path.strip_prefix("view/") {
                id.strip_suffix("/file.html").unwrap_or(id)
            } else {
                path.strip_prefix("embed-video/")?
            };
            if !routing::public_id(id) || !id.bytes().all(|c| c.is_ascii_alphanumeric()) {
                return None;
            }
            return Some(format!("player1.embed-video.p.{id}"));
        }
        let (folder, tail) = match path.trim_end_matches('/').split_once('/') {
            Some((prefix, _)) => {
                let actual = self.prefix(prefix)?;
                if actual.is_empty() {
                    return None;
                }
                (prefix, path.strip_prefix(actual)?.strip_prefix('/')?)
            }
            None if self != DESUSTREAM => ("item", path),
            None => return None,
        };
        // Retain the original public shape. A materialized key is never
        // an arbitrary path or a URL. Only a single file slug is eligible.
        let simple = format!("{}/{tail}", self.origin);
        let link = routing::relay_link(self.origin, &simple)?;
        let slug = link.strip_prefix("relay1.")?;
        Some(format!("player1.{folder}.{slug}"))
    }

    pub fn page(self, key: &str) -> Result<String> {
        let (folder, item) = key
            .strip_prefix("player1.")
            .and_then(|s| s.split_once('.'))
            .ok_or(Failure::Permission)?;
        let prefix = self.prefix(folder).ok_or(Failure::Permission)?;
        let plain = routing::relay_page(self.origin, &format!("relay1.{item}"))?;
        let path = plain.strip_prefix(self.origin).ok_or(Failure::Permission)?;
        let url = if prefix.is_empty() {
            plain
        } else {
            format!("{}/{prefix}{path}", self.origin)
        };
        if self.asset(&url).as_deref() != Some(key) {
            return Err(Failure::Permission);
        }
        Ok(url)
    }

    /// Desu registers four distinct player directories. A relative file
    /// must use the same named branch as the selected embed.
    pub fn listed(self, url: &str, body: &str) -> Result<Vec<Track>> {
        let key = self.asset(url).ok_or(Failure::Permission)?;
        if [
            MODIPLAY,
            USERVIDEO,
            STREAMCASH,
            MOVIEHAB,
            MOVIEHAB_ASIA,
            TAU_VIDEO,
            VOXZER,
        ]
        .contains(&self)
        {
            return Err(Failure::Unsupported);
        }
        if [KRAKENFILES, USERSCLOUD, HUBU].contains(&self) {
            if self.page(&key)? != url {
                return Err(Failure::Permission);
            }
            return html::listed(self, url, body);
        }
        if self == GUPLOAD {
            return gupload::listed(&key, body);
        }
        if self == YOURUPLOAD {
            return yourupload::listed(body);
        }
        if [SEEN, VIDS, EMTURBOVID].contains(&self) {
            return single::listed(self, &key, body);
        }
        let base = if self == DESUSTREAM {
            let folder = key
                .split('.')
                .nth(1)
                .and_then(|folder| self.prefix(folder))
                .ok_or(Failure::Permission)?;
            format!("{}/{folder}", self.origin)
        } else {
            self.origin.to_owned()
        };
        let layout = if self == GOODSTREAM_UNO {
            Layout::Goodstream
        } else if self == WIBUFILE {
            Layout::Wibu
        } else if [SECVIDEO, FSST, DSST].contains(&self) {
            Layout::Secvideo
        } else {
            Layout::Jw
        };
        tracks(&base, self.name, layout, page_scope(body)?, body)
    }

    pub fn proposed(self, url: &str) -> Result<Track> {
        let asset = self.asset(url).ok_or(Failure::Permission)?;
        let name = if self == DESUSTREAM {
            match asset.split('.').nth(1) {
                Some("odchan") => "Desu Odchan",
                Some("arcg") => "Desu Arcg",
                Some("odvip") => "Desu Odvip",
                Some("desudrive") => "Desu Drive",
                _ => return Err(Failure::Permission),
            }
        } else {
            self.name
        };
        let mut track = Track::extracted(
            &format!("{}-{asset}", self.tag),
            "video",
            name,
            self.id,
            &asset,
        )
        .map_err(|_| Failure::InvalidResponse)?;
        track.server = Some(name.into());
        track.seekable = true;
        Ok(track)
    }
}

/// Use this exact match before classifying a URL as direct media. If a
/// registered site has an invalid key, leave that control unavailable.
pub fn registered(url: &str) -> Option<Player> {
    PUBLIC.iter().copied().find(|player| {
        url.strip_prefix(player.origin)
            .is_some_and(|path| path.starts_with('/'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modiplay_is_a_named_relay_only_and_retains_the_exact_item() {
        let url = "https://rozgarlelo.modiplay.xyz/embed/River_07.html";
        let key = "player1.embed.h.River_07";
        assert!(registered(url).is_none());
        assert_eq!(MODIPLAY.page(key).expect("exact page"), url);
        let track = MODIPLAY.proposed(url).expect("named relay");
        assert_eq!(
            track.deferred_key.as_deref(),
            Some("extract/org.omnira.en.modiplay/player1.embed.h.River_07")
        );
        assert!(track.url.is_none() && track.seekable && !track.cast && !track.download);
        assert!(MODIPLAY.listed(url, "<script>sources:[]</script>").is_err());
        for denied in [
            "https://rozgarlelo.modiplay.xyz/redirect",
            "https://rozgarlelo.modiplay.xyz/embed/Other/River",
            "https://rozgarlelo.modiplay.xyz/e/River_07?sub=en",
            "https://rozgarlelo.modiplay.xyz.invalid/e/River_07",
        ] {
            assert!(MODIPLAY.proposed(denied).is_err());
        }
    }

    #[test]
    fn literal_public_players_keep_their_item_and_edition() {
        for site in PUBLIC {
            let path = match *site {
                DESUSTREAM => "arcg/First_09.html",
                KRAKENFILES => "embed-video/First09",
                VOXZER => "view/First_09",
                TAU_VIDEO => "embed/First_09",
                _ => "embed/First_09.html",
            };
            let url = format!("{}/{path}", site.origin);
            if [VOXZER, TAU_VIDEO].contains(site) {
                assert!(site.proposed(&format!("{url}.html")).is_err());
                if *site == VOXZER {
                    assert!(site.proposed(&url.replace("/view/", "/embed/")).is_err());
                }
            }
            let control = site.proposed(&url).expect(site.name);
            let key = site.asset(&url).expect("opaque id");
            assert_eq!(site.page(&key).expect("same page"), url);
            assert_eq!(registered(&url), Some(*site));
            assert_eq!(
                control.deferred_key,
                Some(format!("extract/{}/{key}", site.id))
            );
            assert!(control.url.is_none() && !control.cast && !control.download);
            for bad in [
                format!("{url}?q=1"),
                format!("{url}#more"),
                format!("{url}/next"),
                url.replace("https:", "http:"),
                url.replace("First_09", "premium")
                    .replace("First09", "premium"),
                url.replace("First", "a%2fb"),
                url.replace("/First", "/../First"),
            ] {
                assert!(site.proposed(&bad).is_err());
            }
        }
    }

    #[test]
    fn krakenfiles_view_and_embed_preserve_same_visible_id_only() {
        let page = "https://krakenfiles.com/embed-video/River09";
        for path in [
            "view/River09",
            "view/River09/file.html",
            "embed-video/River09",
        ] {
            let url = format!("{}/{path}", KRAKENFILES.origin);
            let key = KRAKENFILES.asset(&url).expect("listed file");
            assert_eq!(KRAKENFILES.page(&key).as_deref().ok(), Some(page));
        }
        for path in [
            "view/Other/extra",
            "watch/River09",
            "view/login",
            "view/River09/download",
            "embed-video/River09?token",
            "view/River09#part",
            "view/River09/share.html",
        ] {
            assert!(
                KRAKENFILES
                    .asset(&format!("{}/{path}", KRAKENFILES.origin))
                    .is_none()
            );
        }
    }

    #[test]
    fn desu_directories_are_distinct_registrations_of_one_site() {
        for folder in ["arcg", "odchan", "desudrive", "odvip"] {
            let url = format!("{}/{folder}/River_09/", DESUSTREAM.origin);
            let key = DESUSTREAM.asset(&url).expect("literal URL");
            assert_eq!(key, format!("player1.{folder}.d.River_09"));
            assert_eq!(DESUSTREAM.page(&key).expect("exact path"), url);
            assert!(VIDNEST.page(&key).is_err());
        }
        assert!(DESUSTREAM.page("player1.item.p.River_09").is_err());
        assert!(registered("https://desustream.me.invalid/arcg/River09").is_none());
        assert!(registered("https://bigwarp.io:443/e/Film09").is_none());
        assert!(registered("https://www.bigwarp.io/e/Film09").is_none());
    }
}
