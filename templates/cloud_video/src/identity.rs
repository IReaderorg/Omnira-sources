// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit provider IDs and exact release matching. There is no network
//! lookup, title similarity, guessed numbering or cross-site ID translation.

use omnira_source_sdk::{capabilities::Failure, templates::media::Edition};
use serde_json::Value;
use std::collections::BTreeMap;

mod mapped;
pub use mapped::MappedRelease;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Movie,
    Series,
    Anime,
}

impl Kind {
    pub fn edition(self) -> Edition<'static> {
        match self {
            Self::Movie => Edition::movie(),
            Self::Series => Edition::series(),
            Self::Anime => Edition::anime(),
        }
    }

    pub fn as_str(self) -> &'static str {
        self.edition().work_kind
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Namespace {
    Imdb,
    Tmdb,
    Kitsu,
    AniList,
}

impl Namespace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Imdb => "imdb",
            Self::Tmdb => "tmdb",
            Self::Kitsu => "kitsu",
            Self::AniList => "anilist",
        }
    }

    pub fn parse(name: &str) -> Result<Self, Failure> {
        match name {
            "imdb" => Ok(Self::Imdb),
            "tmdb" => Ok(Self::Tmdb),
            "kitsu" => Ok(Self::Kitsu),
            "anilist" => Ok(Self::AniList),
            _ => Err(Failure::Unsupported),
        }
    }

    fn validate(self, value: &str) -> Result<(), Failure> {
        let digits = if self == Self::Imdb {
            value
                .strip_prefix("tt")
                .filter(|s| (1..=18).contains(&s.len()))
                .ok_or(Failure::InvalidResponse)?
        } else {
            if value.starts_with('0') || value.len() > 20 {
                return Err(Failure::InvalidResponse);
            }
            value
        };
        if !digits.bytes().all(|b| b.is_ascii_digit()) || !matches!(digits.parse::<u64>(), Ok(1..))
        {
            return Err(Failure::InvalidResponse);
        }
        Ok(())
    }
}

/// Only IDs for the same work may be added. In particular do not combine a
/// TMDB movie and a TMDB series ID, or a show ID and its episode's IMDb ID.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Ids(BTreeMap<Namespace, String>);

impl Ids {
    pub fn one(namespace: Namespace, value: &str) -> Result<Self, Failure> {
        let mut ids = Self::default();
        ids.insert(namespace, value)?;
        Ok(ids)
    }

    /// Discovery externalId form. Invalid and unsupported inputs fail closed.
    pub fn parse(value: &str) -> Result<Self, Failure> {
        let (name, id) = value.split_once(':').ok_or(Failure::InvalidResponse)?;
        Self::one(Namespace::parse(name)?, id)
    }

    pub fn insert(&mut self, namespace: Namespace, value: &str) -> Result<(), Failure> {
        namespace.validate(value)?;
        if let Some(previous) = self.0.get(&namespace) {
            if previous != value {
                return Err(Failure::InvalidResponse);
            }
        } else {
            self.0.insert(namespace, value.to_owned());
        }
        Ok(())
    }

    /// A provider selects the fields, including any source-specific names.
    /// Missing/null values are absent. Floats, booleans and arrays are invalid.
    pub fn from_fields(fields: &[(Namespace, &Value)]) -> Result<Self, Failure> {
        if fields.len() > 16 {
            return Err(Failure::InvalidResponse);
        }
        let mut ids = Self::default();
        for &(ns, value) in fields {
            match value {
                Value::Null => continue,
                Value::String(s) => ids.insert(ns, s)?,
                Value::Number(n) if n.is_u64() => ids.insert(ns, &n.to_string())?,
                _ => return Err(Failure::InvalidResponse),
            }
        }
        Ok(ids)
    }

    pub fn get(&self, namespace: Namespace) -> Option<&str> {
        self.0.get(&namespace).map(String::as_str)
    }

    pub fn external_ids(&self) -> BTreeMap<String, String> {
        self.0
            .iter()
            .map(|(ns, id)| (ns.as_str().to_owned(), id.clone()))
            .collect()
    }

    /// A common ID must agree, and no other common ID may contradict it.
    pub fn agrees_with(&self, other: &Self) -> bool {
        let mut shared = false;
        for (ns, value) in &self.0 {
            if let Some(candidate) = other.0.get(ns) {
                if candidate != value {
                    return false;
                }
                shared = true;
            }
        }
        shared
    }
}

/// Absolute anime numbers and season-relative numbers are distinct.
/// Explicit season zero and episode zero remain distinct from missing fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Episode {
    Movie,
    Season { season: u32, episode: u32 },
    Absolute(u32),
}

/// Season zero is opt-in. Only a published season and a positive episode
/// can form a numbered TV selection. Absolute anime numbers are independent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Seasons {
    Regular,
    WithSpecials,
}

impl Seasons {
    pub fn pair(self, season: Option<u32>, episode: Option<u32>) -> Option<(u32, u32)> {
        let s = season?;
        let e = episode?;
        (s <= 999_999 && (s != 0 || self == Self::WithSpecials) && (1..=999_999).contains(&e))
            .then_some((s, e))
    }

    pub fn parse(self, season: &str, episode: &str) -> Option<(u32, u32)> {
        let s = match season {
            "0" | "00" => 0,
            _ => coordinate(season).ok()?,
        };
        self.pair(Some(s), coordinate(episode).ok())
    }
}

impl Episode {
    pub fn from_parts(
        kind: Kind,
        season: Option<u32>,
        episode: Option<u32>,
    ) -> Result<Self, Failure> {
        match (kind, season, episode) {
            (Kind::Movie, None, None) => Ok(Self::Movie),
            (Kind::Series | Kind::Anime, Some(season), Some(episode)) => {
                Ok(Self::Season { season, episode })
            }
            (Kind::Anime, None, Some(episode)) => Ok(Self::Absolute(episode)),
            _ => Err(Failure::InvalidResponse),
        }
    }

    pub fn number(self) -> Option<u32> {
        match self {
            Self::Movie => None,
            Self::Season { episode, .. } | Self::Absolute(episode) => Some(episode),
        }
    }

    pub fn validate(self, kind: Kind) -> Result<(), Failure> {
        match (self, kind) {
            (Self::Movie, Kind::Movie | Kind::Anime)
            | (Self::Season { .. }, Kind::Series | Kind::Anime)
            | (Self::Absolute(_), Kind::Anime) => Ok(()),
            _ => Err(Failure::InvalidResponse),
        }
    }
}

/// Edition is a stable, provider-defined key for a specific cut, dub, sub or
/// language. None matches only None. Never substitute another edition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selection {
    pub kind: Kind,
    pub ids: Ids,
    pub episode: Episode,
    pub edition: Option<String>,
}

fn coordinate(s: &str) -> Result<u32, Failure> {
    if (1..=6).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_digit())
        && let Ok(value @ 1..) = s.parse::<u32>()
    {
        return Ok(value);
    }
    Err(Failure::InvalidResponse)
}

impl Selection {
    pub fn new(
        kind: Kind,
        ids: Ids,
        episode: Episode,
        edition: Option<&str>,
    ) -> Result<Self, Failure> {
        let selection = Self {
            kind,
            ids,
            episode,
            edition: edition.map(str::to_owned),
        };
        selection.validate()?;
        Ok(selection)
    }

    /// Read an explicit public target. Supported routes are a bare IMDb
    /// movie, IMDb season:episode, TMDB movie or season:episode, and
    /// Kitsu/AniList absolute anime episodes. Use new for explicit specials,
    /// anime films, and mapped numbering from a trusted provider response.
    pub fn target(kind: Kind, raw: &str, edition: Option<&str>) -> Result<Self, Failure> {
        Self::target_for(kind, raw, edition, Seasons::Regular)
    }

    /// Use WithSpecials only on a native route that can confirm season zero.
    pub fn target_for(
        kind: Kind,
        raw: &str,
        edition: Option<&str>,
        seasons: Seasons,
    ) -> Result<Self, Failure> {
        if raw.len() > 48 {
            return Err(Failure::InvalidResponse);
        }
        let mut fields = raw.split(':');
        let first = fields.next().ok_or(Failure::InvalidResponse)?;
        let (namespace, id) = if first.starts_with("tt") {
            (Namespace::Imdb, first)
        } else {
            (
                Namespace::parse(first)?,
                fields.next().ok_or(Failure::InvalidResponse)?,
            )
        };
        if id.strip_prefix("tt").unwrap_or(id).len() > 12 {
            return Err(Failure::InvalidResponse);
        }
        let ids = Ids::one(namespace, id)?;
        let episode = match (namespace, kind, fields.next(), fields.next(), fields.next()) {
            (Namespace::Imdb | Namespace::Tmdb, Kind::Movie, None, None, None) => Episode::Movie,
            (
                Namespace::Imdb | Namespace::Tmdb,
                Kind::Series | Kind::Anime,
                Some(s),
                Some(e),
                None,
            ) => {
                let (season, episode) = seasons.parse(s, e).ok_or(Failure::InvalidResponse)?;
                if season == 0 && kind != Kind::Series {
                    return Err(Failure::InvalidResponse);
                }
                Episode::Season { season, episode }
            }
            (Namespace::Kitsu | Namespace::AniList, Kind::Anime, Some(e), None, None) => {
                Episode::Absolute(coordinate(e)?)
            }
            _ => return Err(Failure::InvalidResponse),
        };
        Self::new(kind, ids, episode, edition)
    }

    /// The dot-separated form used in a built-in provider handle. The
    /// provider must strip and independently validate any file/edition
    /// suffix. Never drop a suffix just to make a candidate match.
    pub fn payload(kind: Kind, raw: &str, edition: Option<&str>) -> Result<Self, Failure> {
        if raw.len() > 48 || raw.contains(':') {
            return Err(Failure::InvalidResponse);
        }
        Self::target(kind, &raw.replace('.', ":"), edition)
    }

    pub fn validate(&self) -> Result<(), Failure> {
        self.episode.validate(self.kind)?;
        if self.ids.0.is_empty()
            || self.edition.as_deref().is_some_and(|s| {
                matches!(s, "" | "." | "..")
                    || s.len() > 120
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            })
        {
            return Err(Failure::InvalidResponse);
        }
        Ok(())
    }

    pub fn matches(&self, candidate: &Self) -> bool {
        self.validate().is_ok()
            && candidate.validate().is_ok()
            && self.kind == candidate.kind
            && self.episode == candidate.episode
            && self.edition == candidate.edition
            && self.ids.agrees_with(&candidate.ids)
    }

    /// Reject ambiguous rows. Use matches for intentional multiple server
    /// choices, preserving their provider-defined order and distinct file IDs.
    pub fn unique<'a, T>(
        &self,
        candidates: &'a [T],
        identity: impl Fn(&T) -> &Selection,
    ) -> Result<&'a T, Failure> {
        self.validate()?;
        if candidates.len() > 4096 {
            return Err(Failure::InvalidResponse);
        }
        let mut matches = candidates.iter().filter(|row| self.matches(identity(row)));
        let item = matches.next().ok_or(Failure::Unavailable)?;
        if matches.next().is_some() {
            return Err(Failure::InvalidResponse);
        }
        Ok(item)
    }
}
