// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional external-ID join adapted from CineStreamProvider.getExternalIds
//! at CSX 13903aa1. A Kitsu number is never an AniList or seasonal TV ID.
use crate::catalog;
use omnira_source_sdk::{capabilities::Failure, host::settings, preferences::Field};
use serde::Deserialize;

pub(crate) const ORIGIN: &str = "https://arm.haglund.dev";
const OPTIONAL: &str = "catalog.anime_ids";

pub(crate) fn preference() -> Field {
    Field {
        key: OPTIONAL.into(),
        kind: "switch".into(),
        label: "Look up additional anime servers".into(),
        hint: Some("Share the Kitsu title ID with arm.haglund.dev when loading episodes. No episode or account information is sent.".into()),
        defaults: vec!["false".into()],
        ..Field::default()
    }
}

fn positive(id: &str) -> Option<u32> {
    let number = id.parse::<u32>().ok()?;
    (number > 0 && number <= i32::MAX as u32 && number.to_string() == id).then_some(number)
}

// The host drives one continuous walk with the exact cursor returned by
// the prior page. Keep only the public pair here, never an endpoint or token.
pub(crate) fn resume<'a>(
    kitsu: &str,
    cursor: Option<&'a str>,
) -> Result<(Option<&'a str>, Option<u32>), Failure> {
    let Some(suffix) = cursor.and_then(|s| s.strip_prefix("ids.")) else {
        return Ok((cursor, None));
    };
    let mut fields = suffix.splitn(3, '.');
    if fields.next() != Some(kitsu) || positive(kitsu).is_none() {
        return Err(Failure::Stale);
    }
    let mapped = fields.next().and_then(positive).ok_or(Failure::Stale)?;
    let next = fields.next().filter(|s| !s.is_empty()).ok_or(Failure::Stale)?;
    Ok((Some(next), Some(mapped)))
}

#[derive(Deserialize)]
struct ExternalIds {
    kitsu: u32,
    anilist: u32,
}

fn selected(kitsu: u32, text: &str) -> Option<u32> {
    if text.len() > 8192 {
        return None;
    }
    let ids: ExternalIds = serde_json::from_str(text).ok()?;
    (ids.kitsu == kitsu && ids.anilist > 0 && ids.anilist <= i32::MAX as u32)
        .then_some(ids.anilist)
}

pub(crate) fn anilist(kitsu: &str, continuation: bool, prior: Option<u32>) -> Option<u32> {
    if !crate::SWITCHES.supported() || settings::get(OPTIONAL).as_deref() != Some("true") {
        return None;
    }
    if continuation {
        // A first-page miss is final for this enumeration. Do not repeatedly
        // query the service, or introduce a different mapping partway through.
        return prior;
    }
    let kitsu = positive(kitsu)?;
    let url = format!("{ORIGIN}/api/v2/ids?source=kitsu&id={kitsu}");
    let response = catalog::anonymous_get(&url).ok()?;
    selected(kitsu, &catalog::body(response).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reply_must_bind_both_identifiers() {
        assert_eq!(selected(42, r#"{"kitsu":42,"anilist":7300,"imdb":"tt1234"}"#), Some(7300));
        for bad in [
            r#"{"kitsu":41,"anilist":7300}"#,
            r#"{"anilist":7300}"#,
            r#"{"kitsu":42,"anilist":0}"#,
            r#"{"kitsu":42,"anilist":7300,"anilist":7301}"#,
            r#"{"kitsu":42,"anilist":"7300"}"#,
        ] {
            assert_eq!(selected(42, bad), None);
        }
    }

    #[test]
    fn a_mapping_is_scoped_to_one_index_walk_and_one_kitsu_work() {
        assert_eq!(resume("42", Some("ids.42.7300.63.s1-e63")), Ok((Some("63.s1-e63"), Some(7300))));
        assert_eq!(resume("42", Some("63.s1-e63")), Ok((Some("63.s1-e63"), None)));
        assert!(resume("41", Some("ids.42.7300.63.s1-e63")).is_err());
        assert!(resume("42", Some("ids.42.0.63.s1-e63")).is_err());
        assert!(resume("42", Some("ids.42.73")).is_err());
        assert!(resume("42", Some("ids.42.073.63.s1-e63")).is_err());
    }
}
