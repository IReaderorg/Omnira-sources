// SPDX-License-Identifier: Apache-2.0
//! Series directories for Amanga Planet and Arcura Fansub. Keep flat
//! chapter permalinks, but never bind another series' nested chapter.
pub use crate::themesia::{RELATED, browse, details, direct, filters, pages};
use crate::{ChapterRow, DIRECTORY, Reply, SITE, themesia};

fn belongs(book: &str, chapter: &str) -> bool {
    fn relative(url: &str) -> Option<&str> {
        url.strip_prefix(SITE)?
            .strip_prefix(DIRECTORY)?
            .strip_prefix('/')
    }
    let Some(series) = relative(book) else {
        return true;
    };
    let series = series.trim_end_matches('/');
    let Some(candidate) = relative(chapter) else {
        return true;
    };
    let candidate = candidate.trim_end_matches('/');
    candidate
        .split_once('/')
        .is_some_and(|(parent, _)| parent == series)
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let mut rows = themesia::chapters(key)?;
    rows.retain(|chapter| belongs(key, &chapter.key));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_chapters_match_complete_series_segments() {
        let book = format!("{SITE}{DIRECTORY}/rain");
        assert!(belongs(&book, &format!("{book}/one/")));
        assert!(!belongs(&book, &format!("{book}bow/one/")));
        assert!(!belongs(&book, &format!("{SITE}{DIRECTORY}/snow/")));
        assert!(belongs(&book, &format!("{SITE}/rain-one/")));
    }
}
