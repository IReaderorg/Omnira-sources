// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounds published with one public response. No local clock, second
//! request, signature parsing or dependence on the machine's time zone.
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::Track,
    host::utilities,
    protocol::HostHttpResponse,
};

const LAST_SECOND: u64 = 253_402_300_799;
pub const TIME_UTILITY: Feature = Feature::new("host.utilities", 1);
pub const CATALOG_DATES: Feature = Feature::new("host.dates", 1);

#[derive(Clone, Copy, Default)]
pub struct ResponseTime {
    issued: Option<u64>,
    age: u64,
}

fn seconds(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 128 || raw.contains(char::is_control) {
        return None;
    }
    let seconds = utilities::date(raw).ok()?;
    u64::try_from(seconds).ok().filter(|n| *n <= LAST_SECOND)
}

impl ResponseTime {
    pub fn from_response(reply: &HostHttpResponse) -> Self {
        if !TIME_UTILITY.supported() {
            return Self::default();
        }
        let header = |name: &str| {
            let mut values = reply
                .headers
                .iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case(name));
            let (_, value) = values.next()?;
            values.next().is_none().then_some(value.as_str())
        };
        let age = header("age").map_or(0, |s| s.trim().parse().unwrap_or(u64::MAX));
        Self {
            issued: header("date").and_then(seconds),
            age,
        }
    }

    /// Beginning is inclusive. Expiry is exclusive. Cached age may
    /// shorten a window but cannot unlock a future publication.
    pub fn window(self, begin: Option<&str>, end: Option<&str>) -> Result<Option<u64>, Failure> {
        if begin.is_none() && end.is_none() {
            return Ok(None);
        }
        if self.issued.is_none() {
            return Err(Failure::Unavailable);
        }
        let parse = |raw: &str| seconds(raw).ok_or(Failure::InvalidResponse);
        self.bounds(begin.map(parse).transpose()?, end.map(parse).transpose()?)
    }

    /// Check a catalogue page in a single host batch. Invalid bounds hide
    /// their own entry, and no relative calendar text supplies an instant.
    pub fn windows(self, rows: &[(Option<&str>, Option<&str>)]) -> Result<Vec<bool>, Failure> {
        if rows.len() > 4096 {
            return Err(Failure::InvalidResponse);
        }
        let dates: Vec<_> = rows
            .iter()
            .flat_map(|&(a, b)| [a, b])
            .flatten()
            .map(|s| if s.len() <= 128 { s } else { "" })
            .collect();
        if dates.is_empty() {
            return Ok(vec![true; rows.len()]);
        }
        if self.issued.is_none() || !CATALOG_DATES.supported() {
            // An older host can still present entries with no time window.
            return Ok(rows
                .iter()
                .map(|(a, b)| a.is_none() && b.is_none())
                .collect());
        }
        let times = utilities::dates(&dates, None).map_err(|_| Failure::InvalidResponse)?;
        if times.len() != dates.len() {
            return Err(Failure::InvalidResponse);
        }
        let mut times = times.into_iter();
        let mut result = Vec::with_capacity(rows.len());
        for &(start, end) in rows {
            let mut next = || times.next().flatten().and_then(|n| u64::try_from(n).ok());
            let first = start.and_then(|_| next()).map(|t| t.div_ceil(1000));
            let last = end.and_then(|_| next()).map(|t| t / 1000);
            let valid = start.is_some() == first.is_some() && end.is_some() == last.is_some();
            result.push(valid && self.bounds(first, last).is_ok());
        }
        Ok(result)
    }

    pub fn bounds(self, begin: Option<u64>, end: Option<u64>) -> Result<Option<u64>, Failure> {
        if begin.is_none() && end.is_none() {
            return Ok(None);
        }
        if begin.zip(end).is_some_and(|(a, b)| b <= a)
            || begin.into_iter().chain(end).any(|v| v > LAST_SECOND)
        {
            return Err(Failure::InvalidResponse);
        }
        let issued = self.issued.ok_or(Failure::Unavailable)?;
        if begin.is_some_and(|v| issued < v) {
            return Err(Failure::Unavailable);
        }
        if end.is_some_and(|v| issued.saturating_add(self.age) >= v) {
            return Err(Failure::Expired);
        }
        Ok(end)
    }
}

/// Restrict both direct and delegated callbacks. Never extend the
/// publisher's narrower deadline or publish an invalid sentinel value.
pub fn restrict(track: &mut Track, deadline: Option<u64>) -> Result<(), Failure> {
    if track
        .expires_at
        .into_iter()
        .chain(deadline)
        .any(|v| v == 0 || v > LAST_SECOND)
    {
        return Err(Failure::Expired);
    }
    track.expires_at = track.expires_at.into_iter().chain(deadline).min();
    Ok(())
}

/// Stable discriminator for competing public files. The caller supplies
/// only a public ID and a provider quality/role code. URL, query, expiry,
/// translated labels and row position never participate in this key.
pub fn variant(track: &Track, file: Option<&str>, role: Option<&str>) -> u64 {
    let size = format!(
        "{}/{}/{}",
        track.width.unwrap_or(0),
        track.height.unwrap_or(0),
        track.bitrate.unwrap_or(0)
    );
    let fields = [
        file,
        role,
        Some(track.kind.as_str()),
        track.edition.as_deref(),
        track.language.as_deref(),
        track.format.as_deref(),
        track.codec.as_deref(),
        track.dynamic_range.as_deref(),
        Some(&size),
    ];
    let mut hash = 0xcbf29ce484222325_u64;
    for field in fields {
        let field = field.unwrap_or_default();
        for b in (field.len() as u64)
            .to_le_bytes()
            .into_iter()
            .chain(field.bytes())
        {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_response_time_never_unlocks_a_dated_selection() {
        let clock = ResponseTime::default();
        assert_eq!(clock.bounds(None, None), Ok(None));
        assert_eq!(
            clock
                .windows(&[(None, None), (Some("2026-01-01"), None)])
                .unwrap(),
            vec![true, false]
        );
        assert_eq!(clock.bounds(None, Some(800)), Err(Failure::Unavailable));
        let cached = ResponseTime {
            issued: Some(700),
            age: 20,
        };
        assert_eq!(cached.bounds(Some(710), None), Err(Failure::Unavailable));
        assert_eq!(cached.bounds(Some(700), Some(720)), Err(Failure::Expired));
        assert_eq!(cached.bounds(Some(700), Some(721)), Ok(Some(721)));
    }

    #[test]
    fn refreshing_a_location_does_not_change_a_public_file_identity() {
        let mut file = Track::file("movie", "video", "A", "https://cdn.test/a.mp4?v=1".into());
        let key = variant(&file, Some("original"), Some("hd"));
        file.url = Some("https://cdn.test/b.mp4?v=2".into());
        file.expires_at = Some(500);
        restrict(&mut file, Some(600)).unwrap();
        assert_eq!(file.expires_at, Some(500));
        assert_eq!(variant(&file, Some("original"), Some("hd")), key);
        file.codec = Some("h265".into());
        assert_ne!(variant(&file, Some("original"), Some("hd")), key);
        let mut choice = Track::deferred("mirror", "video", "Mirror", "extract/demo/film".into());
        restrict(&mut choice, Some(400)).unwrap();
        assert_eq!(choice.expires_at, Some(400));
    }
}
