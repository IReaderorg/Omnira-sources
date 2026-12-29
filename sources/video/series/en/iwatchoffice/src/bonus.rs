// SPDX-License-Identifier: GPL-3.0-or-later
//! Non-numbered public entries in Cs-Karma/IWTOSearch. No remote inventory,
//! poster or embed lookup. Re-open the public page on selection as usual.
use super::{BookPage, Registration, web};

const SPECIALS: &[(&str, &str)] = &[
    ("webisodes-the-third-floor", "Webisodes - The Third Floor"),
    ("webisodes-the-podcast", "Webisodes - The Podcast"),
    ("webisodes-the-outburst", "Webisodes - The Outburst"),
    ("webisodes-the-mentor", "Webisodes - The Mentor"),
    (
        "webisodes-the-girl-next-door",
        "Webisodes - The Girl Next Door",
    ),
    ("webisodes-the-accountants", "Webisodes - The Accountants"),
    ("webisodes-subtle-sexuality", "Webisodes - Subtle Sexuality"),
    ("webisodes-kevins-loan", "Webisodes - Kevin’s Loan"),
    ("webisodes-blackmail", "Webisodes - Blackmail"),
    ("bloopers-season-8", "Bloopers - Season 8"),
    ("bloopers-season-7", "Bloopers - Season 7"),
    ("bloopers-season-6", "Bloopers - Season 6"),
    ("bloopers-season-5", "Bloopers - Season 5"),
    ("bloopers-season-4", "Bloopers - Season 4"),
    ("bloopers-season-3", "Bloopers - Season 3"),
    ("bloopers-season-2", "Bloopers - Season 2"),
    ("deleted-scenes-season-9", "Deleted Scenes - Season 9"),
    ("deleted-scenes-season-8", "Deleted Scenes - Season 8"),
    ("deleted-scenes-season-7", "Deleted Scenes - Season 7"),
    ("deleted-scenes-season-6", "Deleted Scenes - Season 6"),
    ("deleted-scenes-season-5", "Deleted Scenes - Season 5"),
    ("deleted-scenes-season-4", "Deleted Scenes - Season 4"),
    ("deleted-scenes-season-3", "Deleted Scenes - Season 3"),
    ("deleted-scenes-season-2", "Deleted Scenes - Season 2"),
    ("deleted-scenes-season-1", "Deleted Scenes - Season 1"),
];

pub(super) fn known(path: &str) -> bool {
    let Some(slug) = path.strip_prefix("episode/") else {
        return false;
    };
    let slug = slug.strip_suffix('/').unwrap_or(slug);
    SPECIALS.iter().any(|&(name, _)| slug == name)
}

fn normalized(label: &str) -> String {
    label.to_lowercase().replace('’', "'")
}

pub(super) fn include(page: &mut BookPage, query: &str, n: u32) {
    // Reserve matching specials for the first page even when the very same
    // item is also found later in the site's ordinary episode pagination.
    let query = normalized(query);
    for &(slug, title) in SPECIALS {
        if !normalized(title).contains(&query) && !slug.replace('-', " ").contains(&query) {
            continue;
        }
        let path = format!("episode/{slug}");
        let same = |key: &str| {
            web::path::<Registration>(key).is_some_and(|item| item.trim_end_matches('/') == path)
        };
        if n > 1 {
            page.books.retain(|book| !same(&book.key));
        } else if !page.books.iter().any(|book| same(&book.key))
            && let Some(book) = web::item::<Registration>(&format!("{path}/"), title, None)
        {
            page.books.push(book);
        }
    }
    page.books
        .sort_by_cached_key(|book| normalized(&book.title));
}

#[cfg(test)]
mod tests {
    use super::super::Web;
    use super::*;

    #[test]
    fn only_listed_specials_are_resolvable_and_never_become_numbered_episodes() {
        for &(slug, title) in SPECIALS {
            let path = format!("episode/{slug}/");
            assert!(Registration::playable(&path));
            let part = super::super::part(&path, title).expect("listed special as a playable part");
            assert_eq!(part.target, path);
            assert!(part.number.is_none() && part.season.is_none());
        }
        for bad in [
            "episode/bloopers-season-1",
            "episode/webisodes-private/",
            "episode/deleted-scenes-season-0",
            "episode/webisodes-blackmail//",
        ] {
            assert!(!Registration::playable(bad));
        }
    }

    #[test]
    fn search_does_not_repeat_an_indexed_special() {
        let mut page = web::empty();
        include(&mut page, "Kevin's", 1);
        include(&mut page, "Kevin's", 1);
        assert_eq!(page.books.len(), 1);
        include(&mut page, "Kevin's", 2);
        assert!(page.books.is_empty());
    }
}
