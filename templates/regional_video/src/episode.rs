// SPDX-License-Identifier: Apache-2.0
//! Compare explicit episode evidence only. Never use resolution, a year,
//! an opaque file ID or a control's row number to guess an episode.

pub fn number(word: &str) -> Option<u32> {
    word.parse().ok().filter(|n| (1..=999_999).contains(n))
}

pub type Coordinates = (Option<u32>, Option<u32>);

// A nonnumeric word such as "English" is not an episode. In contrast,
// a numeric zero or an overflow next to an explicit marker is invalid.
fn marker(raw: &str) -> Option<Option<u32>> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Some(None);
    }
    number(raw).map(Some)
}

/// None means that the label contradicts itself or the selected row.
/// An unnumbered server control contributes no new evidence.
pub fn include((mut season, mut episode): Coordinates, label: &str) -> Option<Coordinates> {
    let mut expect = None;
    for word in label.split(|c: char| !c.is_ascii_alphanumeric()).filter(|v| !v.is_empty()) {
        let w = word.to_ascii_lowercase();
        match w.as_str() {
            "season" | "s" => { expect = Some('s'); continue; }
            "episode" | "ep" | "e" => { expect = Some('e'); continue; }
            _ => {}
        }
        let (s, e) = if let Some(v) = w.strip_prefix("season") {
            (marker(v)?, None)
        } else if let Some(v) = w.strip_prefix('s') {
            match v.split_once('e') {
                Some((s, e)) => (marker(s)?, marker(e)?),
                None => (marker(v)?, None),
            }
        } else if let Some(v) = w.strip_prefix("episode")
            .or_else(|| w.strip_prefix("ep")).or_else(|| w.strip_prefix('e'))
        {
            (None, marker(v)?)
        } else {
            match expect {
                Some('s') => (marker(&w)?, None),
                Some('e') => (None, marker(&w)?),
                _ => (None, None),
            }
        };
        expect = None;
        if s.is_some() && season.is_some() && s != season
            || e.is_some() && episode.is_some() && e != episode
        {
            return None;
        }
        season = season.or(s);
        episode = episode.or(e);
    }
    Some((season, episode))
}

pub fn explicit(label: &str) -> Option<Coordinates> {
    include((None, None), label)
}

pub fn agrees(selected: Coordinates, labels: &[&str]) -> bool {
    labels.iter().try_fold(selected, |pos, text| include(pos, text)).is_some()
}

/// Only the public named file itself is episode evidence. Directory
/// components may instead identify an unrelated CDN or its storage tier.
pub fn filename(url: &str) -> &str {
    url.split(['?', '#']).next().and_then(|url| url.rsplit('/').next())
        .filter(|name| name.contains('.')).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_and_ambiguous_coordinates_do_not_match() {
        let expected = (Some(2), Some(7));
        assert!(agrees(expected, &["Season 02", "Ep 7 1080p", "Studio.S02E07.mp4"]));
        assert!(agrees(expected, &["Quiet River (2018)", "720p", "Dual Audio"]));
        assert!(!agrees(expected, &["S02E08 720p"]));
        assert!(!agrees(expected, &["Episode 7 + Episode 8"]));
        assert!(!agrees(expected, &["S1E7"]));
        for invalid in ["S02E00", "E0", "Season 0", "Episode 1000000", "EP9999999999999"] {
            assert!(!agrees(expected, &[invalid]));
        }
        assert!(agrees(expected, &["Server 2", "English 1080p", "Episode 07"]));
        assert!(!agrees((None, None), &["S02E07", "Episode 8"]));
        assert!(explicit("Episode 7 or Ep 8").is_none());
        assert_eq!(explicit("FSL 1080p"), Some((None, None)));
        assert_eq!(filename("https://video.example.org/s1e1/cloud.mp4?v=5"), "cloud.mp4");
        assert_eq!(filename("https://video.example.org/s1e1"), "");
    }
}
