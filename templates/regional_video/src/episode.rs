// SPDX-License-Identifier: Apache-2.0
//! Compare explicit episode evidence only. Never use resolution, a year,
//! an opaque file ID or a control's row number to guess an episode.

fn digit(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        '٠'..='٩' => Some(c as u32 - '٠' as u32),
        '۰'..='۹' => Some(c as u32 - '۰' as u32),
        '०'..='९' => Some(c as u32 - '०' as u32),
        '০'..='৯' => Some(c as u32 - '০' as u32),
        _ => None,
    }
}

fn digits(raw: &str) -> bool {
    !raw.is_empty() && raw.chars().all(|c| digit(c).is_some())
}

pub fn number(word: &str) -> Option<u32> {
    word.chars()
        .try_fold(0_u32, |n, c| n.checked_mul(10)?.checked_add(digit(c)?))
        .filter(|n| (1..=999_999).contains(n))
}

pub type Coordinates = (Option<u32>, Option<u32>);

/// Bind two independently scoped controls. Neither an omitted season nor
/// an omitted episode can erase the other control's explicit coordinate.
pub fn merge((s, e): Coordinates, (other_s, other_e): Coordinates) -> Option<Coordinates> {
    if s.zip(other_s).is_some_and(|(a, b)| a != b) || e.zip(other_e).is_some_and(|(a, b)| a != b) {
        return None;
    }
    Some((s.or(other_s), e.or(other_e)))
}

// A nonnumeric word such as "English" is not an episode. In contrast,
// a numeric zero or an overflow next to an explicit marker is invalid.
fn marker(raw: &str) -> Option<Option<u32>> {
    if !digits(raw) {
        return Some(None);
    }
    number(raw).map(Some)
}

fn compact(word: &str) -> Option<Coordinates> {
    if let Some(v) = ["season", "staffel", "الموسم", "موسم"]
        .into_iter()
        .find_map(|prefix| word.strip_prefix(prefix))
    {
        return Some((marker(v)?, None));
    }
    if let Some(v) = word.strip_prefix('s') {
        if let Some((left, right)) = v.split_once('e')
            && digits(left)
        {
            let right = right.strip_prefix('p').unwrap_or(right);
            // S02E03E04 and S02E are not evidence of a single episode.
            return Some((Some(number(left)?), Some(number(right)?)));
        }
        return Some((marker(v)?, None));
    }
    if let Some(v) = [
        "episode",
        "folge",
        "الحلقة",
        "الحلقه",
        "حلقة",
        "حلقه",
        "ep",
        "e",
    ]
    .into_iter()
    .find_map(|prefix| word.strip_prefix(prefix))
    {
        if v.chars().next().is_some_and(|c| c.is_numeric()) {
            return Some((None, Some(number(v)?)));
        }
        return Some((None, None));
    }
    // An explicit two-digit season and episode is different from a video
    // dimension such as 1280x720. Do not interpret "x264" as an episode.
    if let Some((s, e)) = word.split_once('x')
        && (1..=2).contains(&s.chars().count())
        && (1..=2).contains(&e.chars().count())
        && digits(s)
        && digits(e)
    {
        return Some((Some(number(s)?), Some(number(e)?)));
    }
    Some((None, None))
}

/// None means that the label contradicts itself or the selected row.
/// An unnumbered server control contributes no new evidence.
pub fn include((mut season, mut episode): Coordinates, label: &str) -> Option<Coordinates> {
    let mut expect = None;
    let mut previous = false;
    let mut range = false;
    let mut tail = label;
    while let Some(start) = tail.find(char::is_alphanumeric) {
        let (gap, rest) = tail.split_at(start);
        let end = rest
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(rest.len());
        let word = &rest[..end];
        tail = &rest[end..];
        // An abbreviated range is not a single-item button. A quality
        // suffix such as " - 1080p" still belongs to this item.
        if (range || previous && gap.contains(['-', '–', '—', '~', '+', '&', '/', ',', '،']))
            && digits(word)
        {
            return None;
        }
        let w = word.to_ascii_lowercase();
        range = previous
            && matches!(
                w.as_str(),
                "to" | "through"
                    | "and"
                    | "or"
                    | "bis"
                    | "und"
                    | "oder"
                    | "إلى"
                    | "الى"
                    | "و"
                    | "أو"
            );
        previous = false;
        if range {
            continue;
        }
        match w.as_str() {
            "season" | "s" | "staffel" | "الموسم" | "موسم" => {
                expect = Some('s');
                continue;
            }
            "episode" | "ep" | "e" | "folge" | "الحلقة" | "الحلقه" | "حلقة" | "حلقه" =>
            {
                expect = Some('e');
                continue;
            }
            _ => {}
        }
        let (s, e) = match expect.take() {
            Some('s') if digits(&w) => (marker(&w)?, None),
            Some('e') if digits(&w) => (None, marker(&w)?),
            _ => compact(&w)?,
        };
        previous = s.is_some() || e.is_some();
        (season, episode) = merge((season, episode), (s, e))?;
    }
    Some((season, episode))
}

pub fn explicit(label: &str) -> Option<Coordinates> {
    include((None, None), label)
}

pub fn agrees(selected: Coordinates, labels: &[&str]) -> bool {
    labels
        .iter()
        .try_fold(selected, |pos, text| include(pos, text))
        .is_some()
}

/// Only the public named file itself is episode evidence. Directory
/// components may instead identify an unrelated CDN or its storage tier.
pub fn filename(url: &str) -> &str {
    url.split(['?', '#'])
        .next()
        .and_then(|url| url.rsplit('/').next())
        .filter(|name| name.contains('.'))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combine_independent_heading_control_and_filename_evidence() {
        let first = merge((Some(2), None), (None, Some(7))).expect("same selection");
        assert_eq!(first, (Some(2), Some(7)));
        assert_eq!(merge(first, (None, None)), Some(first));
        assert_eq!(merge(first, (Some(2), Some(7))), Some(first));
        assert!(merge(first, (Some(3), None)).is_none());
        assert!(merge(first, (None, Some(8))).is_none());
    }

    #[test]
    fn unrelated_and_ambiguous_coordinates_do_not_match() {
        let expected = (Some(2), Some(7));
        assert!(agrees(
            expected,
            &["Season 02", "Ep 7 1080p", "Studio.S02E07.mp4"]
        ));
        assert!(agrees(
            expected,
            &["Quiet River (2018)", "720p", "Dual Audio"]
        ));
        assert!(!agrees(expected, &["S02E08 720p"]));
        assert!(!agrees(expected, &["Episode 7 + Episode 8"]));
        assert!(!agrees(expected, &["S1E7"]));
        for invalid in [
            "S02E00",
            "E0",
            "Season 0",
            "Episode 1000000",
            "EP9999999999999",
        ] {
            assert!(!agrees(expected, &[invalid]));
        }
        assert!(agrees(
            expected,
            &["Server 2", "English 1080p", "Episode 07"]
        ));
        assert!(!agrees((None, None), &["S02E07", "Episode 8"]));
        assert!(explicit("Episode 7 or Ep 8").is_none());
        assert_eq!(explicit("FSL 1080p"), Some((None, None)));
        assert_eq!(
            filename("https://video.example.org/s1e1/cloud.mp4?v=5"),
            "cloud.mp4"
        );
        assert_eq!(filename("https://video.example.org/s1e1"), "");
    }

    #[test]
    fn localized_compact_controls_and_abbreviated_ranges_preserve_one_item() {
        let selected = (Some(2), Some(3));
        for single in [
            "Staffel02 Folge03",
            "الموسم٢ الحلقة٣",
            "S০২E০৩",
            "০২x০৩",
            "٠٢x٠٣",
        ] {
            assert_eq!(explicit(single), Some(selected), "{single}");
        }
        assert!(agrees(selected, &["Episode 3 - 1080p", "1280x720"]));
        for other in [
            "Staffel02 Folge04",
            "الموسم٢ الحلقة٤",
            "S০২E০৪",
            "E3~4",
            "Episode 3 to 4",
            "Episode 3 and 4",
            "Folge03 bis 04",
            "الحلقة ٣ إلى ٤",
            "٠٢x٠٤",
        ] {
            assert!(!agrees(selected, &[other]), "{other}");
        }
    }

    #[test]
    fn explicit_localized_and_compact_episode_evidence_agrees_across_controls() {
        let expected = (Some(2), Some(7));
        for label in [
            "الموسم ٢ الحلقة ٠٧",
            "Staffel 2 Folge 7",
            "Season २ Ep ०७",
            "S02EP07 - 1080p",
            "02x07",
            "S02E07 1280x720",
            "حلقة ۷",
        ] {
            assert!(agrees(expected, &[label]), "{label}");
        }
        for other in [
            "الموسم ٢ الحلقة ٨",
            "Staffel 3 Folge 7",
            "S02EP08",
            "2x08",
            "E7-8",
            "S02E07+08",
            "S02E07E08",
            "Episode 7 / 8",
            "E0",
            "الحلقة ٠",
        ] {
            assert!(!agrees(expected, &[other]), "{other}");
        }
        assert_eq!(
            explicit("x264 3840x2160 English Server 2"),
            Some((None, None))
        );
        assert_eq!(number("+7"), None);
        assert_eq!(number("٧"), Some(7));
    }
}
