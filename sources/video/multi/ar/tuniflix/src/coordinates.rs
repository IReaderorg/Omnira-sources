// SPDX-License-Identifier: Apache-2.0
//! Bind a film or an identified episode to the same site path across
//! catalog selection and provider lookup. No labels enter the opaque key.
use crate::{Registration, arabic};
use omnira_regional_video::web::{Result, Web};
use omnira_source_sdk::capabilities::Failure;

fn coordinate(prefix: &str) -> Result<(u32, u32)> {
    let (season, episode) = prefix
        .strip_prefix('e')
        .and_then(|s| s.split_once('-'))
        .ok_or(Failure::Permission)?;
    let s = arabic::digits(season).ok_or(Failure::Permission)?;
    let n = arabic::digits(episode).ok_or(Failure::Permission)?;
    if format!("e{s}-{n}") != prefix {
        return Err(Failure::Permission);
    }
    Ok((s, n))
}

pub(super) struct Selected {
    pub(super) url: String,
    pub(super) episode: Option<(u32, u32)>,
}

impl Selected {
    pub(super) fn from_key(key: &str, kind: &str) -> Result<Self> {
        let (tag, path) = key.split_once('/').ok_or(Failure::Permission)?;
        let path = arabic::expand(path)?;
        let episode = match (kind, tag) {
            ("movie", "film") if Registration::kind(&path)? == "movie" => None,
            ("series", code) => Some(coordinate(code)?),
            _ => return Err(Failure::Permission),
        };
        let url = arabic::url(&path).ok_or(Failure::Permission)?;
        Ok(Self { url, episode })
    }

    pub(super) fn confirm(&self, text: &str) -> Result<()> {
        if arabic::blocked(text) {
            return Err(Failure::Permission);
        }
        if let Some((s, n)) = self.episode {
            arabic::compatible(Some(n), arabic::episode(text))?;
            arabic::compatible(Some(s), arabic::season(text))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_inferred_first_season_or_compound_episode() {
        assert_eq!(coordinate("e2-19"), Ok((2, 19)));
        for raw in ["e0-19", "e2-0", "e2-19-20", "e2-19.5", "e2-019"] {
            assert!(coordinate(raw).is_err());
        }
    }
}
