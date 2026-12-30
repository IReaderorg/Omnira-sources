// SPDX-License-Identifier: Apache-2.0
//! Index requests emit opaque choices. A direct file is rediscovered on
//! the exact selected page before the reader reviews its media origin.
use super::{Catalog, EPISODES, article, details, index, page, protected, public_path, routes};
use omnira_regional_video::{
    Site, episode, media,
    players::pixeldrain,
    routing,
    web::{self, Result},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::media::Edition,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hasher},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Position {
    Movie,
    Episode(u32, u32),
}

impl Position {
    pub fn id(self) -> String {
        match self {
            Self::Movie => "film".into(),
            Self::Episode(s, e) => format!("s{s}e{e}"),
        }
    }

    fn decode(value: &str) -> Result<Self> {
        if value == "film" {
            return Ok(Self::Movie);
        }
        let (s, e) = value
            .strip_prefix('s')
            .and_then(|v| v.split_once('e'))
            .ok_or(Failure::Permission)?;
        let n = |v: &str| v.parse::<u32>().ok().filter(|n| (1..=999_999).contains(n));
        let pos = Self::Episode(
            n(s).ok_or(Failure::Permission)?,
            n(e).ok_or(Failure::Permission)?,
        );
        if pos.id() != value {
            return Err(Failure::Permission);
        }
        Ok(pos)
    }

    pub fn edition(self) -> Edition<'static> {
        match self {
            Self::Movie => Edition::movie(),
            Self::Episode(..) => Edition::series(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Route {
    pub origin: &'static str,
    pub path: String,
    pub directory: bool,
}

impl Route {
    pub fn article(path: &str) -> Result<Self> {
        Ok(Self {
            origin: Catalog::BASE,
            path: public_path(path)?.into(),
            directory: false,
        })
    }

    pub fn directory(page: &str, href: &str) -> Option<Self> {
        if href.starts_with("//")
            || href.contains(['?', '#', '%', '\\'])
            || href.split('/').any(|v| matches!(v, "." | ".."))
        {
            return None;
        }
        let url = web::direct_url(page, href)?;
        let (origin, path) = [Catalog::BASE, EPISODES].into_iter().find_map(|origin| {
            let path = url.strip_prefix(origin)?.strip_prefix('/')?;
            Some((origin, public_path(path).ok()?))
        })?;
        if url == page || routes::km_route(&url).is_some() {
            return None;
        }
        Some(Self {
            origin,
            path: path.to_owned(),
            directory: true,
        })
    }

    pub fn url(&self) -> String {
        format!("{}/{}", self.origin, self.path)
    }

    pub fn provider(&self) -> &'static str {
        if self.origin == EPISODES {
            "kmepisodes"
        } else {
            "kmmovies"
        }
    }

    fn handle(&self, pos: Position) -> String {
        let scope = if self.directory { "list" } else { "post" };
        let suffix = if self.path.ends_with('/') { "d" } else { "p" };
        let path = self.path.trim_end_matches('/').replace('/', ".");
        format!(
            "builtin.{}.{}.{}.{scope}.{suffix}.{path}",
            self.provider(),
            pos.edition().work_kind,
            pos.id(),
        )
    }

    fn decode(handle: &str, provider: &str) -> Result<(Self, Position)> {
        let rest = handle
            .strip_prefix(&format!("builtin.{provider}."))
            .ok_or(Failure::Permission)?;
        let mut pieces = rest.splitn(5, '.');
        let kind = pieces.next().ok_or(Failure::Permission)?;
        let pos = Position::decode(pieces.next().ok_or(Failure::Permission)?)?;
        let directory = match pieces.next() {
            Some("post") if provider == "kmmovies" => false,
            Some("list") if pos != Position::Movie => true,
            _ => return Err(Failure::Permission),
        };
        let origin = match provider {
            "kmmovies" => Catalog::BASE,
            "kmepisodes" => EPISODES,
            _ => return Err(Failure::Permission),
        };
        let suffix = match pieces.next() {
            Some("d") => "/",
            Some("p") => "",
            _ => return Err(Failure::Permission),
        };
        let mut path = pieces.next().ok_or(Failure::Permission)?.replace('.', "/");
        path.push_str(suffix);
        public_path(&path)?;
        let route = Self {
            origin,
            path,
            directory,
        };
        if pos.edition().work_kind != kind || handle != route.handle(pos) {
            return Err(Failure::Permission);
        }
        Ok((route, pos))
    }

    pub fn server(&self, pos: Position) -> Result<Track> {
        let label = if self.origin == EPISODES {
            "MagicLinks"
        } else {
            Catalog::NAME
        };
        let key = format!("{}-{}", self.provider(), identity(&self.path));
        let mut track = Track::playback_server(&key, "video", label, &self.handle(pos))?;
        track.seekable = true;
        Ok(track)
    }
}

fn identity(value: &str) -> String {
    let mut id = DefaultHasher::new();
    id.write(value.as_bytes());
    format!("{:016x}", id.finish())
}

pub struct Sheet {
    pub route: Route,
    pub tracks: BTreeMap<Position, Vec<Track>>,
}

impl Sheet {
    pub fn new(route: Route) -> Self {
        Self {
            route,
            tracks: BTreeMap::new(),
        }
    }

    /// One public file or service ID cannot establish two different
    /// episodes. Remove only that ambiguous control, including any repeated
    /// mention of it. Distinct files for either row remain selectable.
    pub fn unique_items(mut self) -> Self {
        fn id(track: &Track) -> Option<&str> {
            track.deferred_key.as_deref().or(track.url.as_deref())
        }
        let mut first = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        for (pos, tracks) in &self.tracks {
            for key in tracks.iter().filter_map(id) {
                let previous = first.entry(key).or_insert(*pos);
                if *previous != *pos {
                    ambiguous.insert(key.to_owned());
                }
            }
        }
        if !ambiguous.is_empty() {
            self.tracks.retain(|_, tracks| {
                tracks.retain(|track| id(track).is_some_and(|key| !ambiguous.contains(key)));
                tracks.iter().any(|track| track.kind == "video")
            });
        }
        self
    }

    pub fn add(
        &mut self,
        pos: Position,
        href: &str,
        label: &str,
        mime: Option<&str>,
        hreflang: Option<&str>,
    ) -> Result<()> {
        if protected(href)
            || protected(label)
            || label.len() > 512
            || href.len() > 2048
            || href.starts_with("//")
            || href.contains(['?', '#', '%', '\\'])
            || href.split('/').any(|s| matches!(s, ".." | "."))
        {
            return Ok(());
        }
        let Some(url) = web::direct_url(&self.route.url(), href) else {
            return Ok(());
        };
        let scope = match pos {
            Position::Movie => (None, None),
            Position::Episode(s, e) => (Some(s), Some(e)),
        };
        if !episode::agrees(scope, &[label])
            || pos == Position::Movie && episode::explicit(label) != Some((None, None))
        {
            return Ok(());
        }
        let (lang, multi) = media::audio_hint(label);
        let q = media::quality(label).or_else(|| media::quality(&url));
        let id = identity(&url);
        let mut track = if let Some(service) = routes::km_route(&url) {
            service.proposed(&url)?
        } else if let Some(track) = routes::km_file(&url) {
            if !routing::ROUTING.supported() {
                return Ok(());
            }
            track
        } else if pixeldrain::registered(&url).is_some() {
            let Some(asset) = pixeldrain::multi2(&url, mime) else {
                return Ok(());
            };
            asset
        } else if let Some(offer) = routes::public_player_for(&url, pos.edition()) {
            // KMMovies.loadLinks calls loadExtractor only after the named
            // Multi2 handlers. A literal player is a choice, never a GET
            // using the catalog grant or an inferred direct media file.
            offer
        } else if routes::public_player_origin(&url)
            && media::video(&url, None, Catalog::NAME, None, None, None, &id).is_none()
            && hreflang
                .and_then(|v| media::caption(&url, v, None))
                .is_none()
        {
            // A stale or kind-incompatible embed cannot be reclassified
            // as an extensionless stream by a misleading MIME attribute.
            return Ok(());
        } else if let Some(mut caption) = hreflang.and_then(|v| media::caption(&url, v, mime)) {
            caption.key.push_str(&format!(":{id}"));
            caption
        } else if let Some(mut file) = media::video(&url, mime, Catalog::NAME, q, None, lang, &id) {
            file.seekable = true;
            file
        } else {
            return Ok(());
        };
        if let Some(url) = track.url.as_deref()
            && (!episode::agrees(scope, &[label, episode::filename(url)])
                || pos == Position::Movie
                    && episode::explicit(episode::filename(url)) != Some((None, None)))
        {
            return Ok(());
        }
        if track.deferred_key.is_some() {
            media::describe_choice(&mut track, label, "बहुभाषी");
        } else if track.kind == "video" && multi {
            track.edition = Some("बहुभाषी".to_owned());
        }
        let tracks = self.tracks.entry(pos).or_default();
        if tracks
            .iter()
            .any(|v| v.key == track.key || v.url.is_some() && v.url == track.url)
        {
            return Ok(());
        }
        if tracks.len() == 64 {
            return Err(Failure::InvalidResponse);
        }
        tracks.push(track);
        Ok(())
    }
}

pub fn selected(request: &Request, handle: &str, provider: &str) -> Result<Page> {
    if request.playback_links()? != Some(handle) || request.cursor.is_some() {
        return Err(Failure::Permission);
    }
    let (route, pos) = Route::decode(handle, provider)?;
    let mut sheet = if route.directory {
        let Position::Episode(season, _) = pos else {
            return Err(Failure::Permission);
        };
        let body = page::request_page(route.origin, &route.url())?;
        index::directory(route, &body, season, "")?
    } else {
        let body = article(&route.path)?;
        let book = details(&route.path, &body)?;
        index::post(route, &body, &book.title)?.0
    };
    // Refresh the exact selected row, never aggregate all seasons or
    // follow the newly offered services on this provider's authority.
    let tracks = sheet.tracks.remove(&pos).ok_or(Failure::Stale)?;
    routing::selected(request, pos.edition(), Catalog::NAME, tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_cannot_inherit_another_episode_by_an_ambiguous_label_or_filename() {
        let route = Route::article("quiet/").expect("article");
        let mut sheet = Sheet::new(route);
        let pos = Position::Episode(1, 2);
        let add = |items: &mut Sheet, file: &str, label: &str| {
            let url = format!("https://files.example.org/{file}");
            items
                .add(pos, &url, label, None, None)
                .expect("read control");
        };
        add(&mut sheet, "quiet.S01E03.mp4", "Hindi 1080p");
        add(&mut sheet, "other.mp4", "Episode 2 + Episode 3");
        assert!(sheet.tracks.is_empty());
        add(&mut sheet, "quiet.S01E02.mp4", "Hindi 720p");
        assert_eq!(sheet.tracks[&pos].len(), 1);
    }

    #[test]
    fn repeated_direct_and_installed_items_cannot_change_the_selected_episode() {
        let mut sheet = Sheet::new(Route::article("river/").unwrap());
        for n in [2, 3, 4] {
            let pos = Position::Episode(1, n);
            for url in [
                "https://send.now/River09",
                "https://media.example.org/same.mp4",
            ] {
                sheet
                    .add(pos, url, "720p", None, None)
                    .expect("visible control");
            }
            if n == 3 {
                sheet
                    .add(
                        pos,
                        "https://media.example.org/river.S01E03.mp4",
                        "1080p",
                        None,
                        None,
                    )
                    .expect("separate file");
            }
        }
        let valid = sheet.unique_items();
        assert_eq!(valid.tracks.len(), 1);
        let controls = &valid.tracks[&Position::Episode(1, 3)];
        assert_eq!(controls.len(), 1);
        assert_eq!(
            controls[0].url.as_deref(),
            Some("https://media.example.org/river.S01E03.mp4")
        );
    }

    #[test]
    fn a_movie_does_not_implicitly_use_a_series_only_embed_or_foreign_kind() {
        let mut sheet = Sheet::new(Route::article("river/").unwrap());
        let file = "https://sendvid.com/embed/River09";
        sheet
            .add(Position::Movie, file, "720p", Some("video/mp4"), None)
            .unwrap();
        assert!(sheet.tracks.is_empty());
        let episode = Position::Episode(1, 2);
        sheet.add(episode, file, "720p Hindi", None, None).unwrap();
        let track = &sheet.tracks[&episode][0];
        assert_eq!(
            track.deferred_key.as_deref(),
            Some("extract/org.omnira.es.sendvid/e.River09")
        );
        assert_eq!(track.language.as_deref(), Some("hi"));
        assert!(track.url.is_none() && !track.cast && !track.download);
    }

    #[test]
    fn keys_do_not_switch_site_kind_or_coordinate() {
        let page = "https://kmmovies.casa/quiet/";
        let route = Route::directory(page, "https://episodes.magiclinks.lol/quiet/s2/").unwrap();
        let pos = Position::Episode(2, 7);
        let handle = route.handle(pos);
        assert_eq!(Route::decode(&handle, "kmepisodes").unwrap(), (route, pos));
        assert!(Route::decode(&handle, "kmmovies").is_err());
        for bad in ["s02e7", "s2e0", "s2e7.pack", "film"] {
            assert!(Route::decode(&handle.replace("s2e7", bad), "kmepisodes").is_err());
        }
        for bad in [
            "//episodes.magiclinks.lol/quiet/",
            "https://episodes.magiclinks.lol.invalid/quiet/",
            "/quiet/../elsewhere",
            "/login",
            "/quiet/?id=1",
            "https://other.example.org/show",
        ] {
            assert!(Route::directory(page, bad).is_none());
        }
    }
}
