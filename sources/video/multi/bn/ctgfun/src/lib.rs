// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;

omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const ID: &str = "org.omnira.bn.ctgfun";
const LINKS: Option<catalog::Links> = None;
const NAME: &str = "CTG Fun FTP";
const LANG: &str = "bn";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://movie.ctgfun.com"];
const DESCRIPTION: &str = "Browse public CTG Fun movie and series folders. Search reads one catalog section at a time. Only same-site HTTPS media is supported.";

#[cfg(test)]
mod tests;

use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    host::utilities::html_rows,
    protocol::*,
    templates::media::{Edition, season},
};
use std::collections::{BTreeMap, BTreeSet};

const SECTIONS: &[(&str, &str)] = &[
    ("tv", "TV Series"),
    ("tv3", "TV Series Part 3"),
    ("anime", "Anime"),
    ("english", "English Movies"),
    ("hindi", "Hindi Movies"),
    ("south", "South Indian Movies"),
    ("pakistani", "Pakistani Movies"),
    ("4k", "4K Movies"),
    ("imdb", "IMDb Top Movies"),
];
const ROOTS: [&str; 9] = [
    "disk9/TV%20SERIES/",
    "disk6/TV%20Series%20Part%20Three/",
    "disk7/ANIME%20-%20PART%20TWO/",
    "disk1/English%20Movies/",
    "disk3/Hindi%20Movies/",
    "disk4/South%20Indian%20Movies/",
    "disk4/Pakistani%20Movies/",
    "disk5/4K%20Movies%20Collection/",
    "disk7/IMDB%20TOP%20MOVIES/",
];

fn kind(path: &str) -> &'static str {
    if path.starts_with(ROOTS[2]) {
        "anime"
    } else if path.starts_with(ROOTS[0]) || path.starts_with(ROOTS[1]) {
        "series"
    } else {
        "movie"
    }
}

// A listing can only nominate a literal child. No parent links, hidden
// entries, absolute URLs, query strings or encoded path separators.
fn child(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.replace("%20", "")
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_().,+~'[]!&".contains(&c))
}

fn bucket(s: &str) -> bool {
    (s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic())
        || (s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()))
}

fn identify(path: &str) -> Result<&str, Failure> {
    let dir = ROOTS
        .iter()
        .find_map(|root| path.strip_prefix(root))
        .and_then(|p| p.strip_suffix('/'))
        .filter(|_| path.len() <= 225)
        .ok_or(Failure::Permission)?;
    let leaf = match dir.split_once('/') {
        Some((folder, leaf)) if bucket(folder) => leaf,
        Some(_) => return Err(Failure::Permission),
        None => dir,
    };
    if !child(leaf) || bucket(leaf) {
        return Err(Failure::InvalidResponse);
    }
    Ok(path)
}

fn display(raw: &str) -> String {
    raw.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .replace("%20", " ")
        .replace('_', " ")
}

fn media_file(s: &str) -> Option<&str> {
    if !child(s) {
        return None;
    }
    let ext = s.rsplit_once('.')?.1;
    if !matches!(ext.to_ascii_lowercase().as_str(), "mp4" | "m4v") {
        return None;
    }
    if s.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| {
        ["preview", "sample", "trailer", "teaser"]
            .iter()
            .any(|name| t.eq_ignore_ascii_case(name))
    }) {
        return None;
    }
    Some(s)
}

struct ListingPage {
    dirs: Vec<String>,
    files: Vec<String>,
}

fn directory(path: &str) -> Result<ListingPage, Failure> {
    let body = catalog::get(&format!("{}/{path}", ORIGINS[0]))?;
    // The index supplies both folder and media controls. A file-shaped
    // name on a disabled or protected row does not make it available.
    const CLEAR: &str = concat!(
        ":not([hidden]):not([disabled]):not([aria-disabled=true]):not(.locked)",
        ":not([data-premium]):not([data-protected]):not([data-locked]):not([data-drm])",
        ":not([data-license]):not([data-encrypted]):not([data-headers]):not([data-cookie])"
    );
    let rows = html_rows(
        &body,
        &format!("tr{CLEAR}"),
        &[(&format!("td a[href]{CLEAR}"), "href"), ("img[alt]", "alt")],
        2048,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut list = ListingPage {
        dirs: vec![],
        files: vec![],
    };
    for row in rows {
        let [Some(href), alt] = row.as_slice() else {
            continue;
        };
        if !seen.insert(href.clone()) || alt.as_deref() == Some("[PARENTDIR]") {
            continue;
        }
        if alt.as_deref() == Some("[DIR]") {
            if let Some(dir) = href.strip_suffix('/').filter(|d| child(d)) {
                list.dirs.push(dir.to_owned());
            }
        } else if let Some(file) = media_file(href) {
            list.files.push(file.to_owned());
        }
    }
    Ok(list)
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    // Do not fan out searches to every directory or forward queries to a
    // metadata site. Search one approved section per page, plus an exact
    // initial/year bucket if this specific index advertises it.
    let term = search.map(str::to_ascii_lowercase);
    let (root, offset) = if search.is_some() {
        (
            *ROOTS.get(page as usize - 1).ok_or(Failure::Unsupported)?,
            0,
        )
    } else {
        let pos = SECTIONS
            .iter()
            .position(|&(k, _)| k == section)
            .ok_or(Failure::Unsupported)?;
        (ROOTS[pos], page as usize - 1)
    };
    let tree = directory(root)?;
    let folders: Vec<_> = tree.dirs.iter().filter(|s| bucket(s)).collect();
    let mut entries: Vec<_> = tree
        .dirs
        .iter()
        .filter(|s| !bucket(s))
        .map(|s| format!("{root}{s}/"))
        .collect();
    let direct = entries.len().div_ceil(64);
    let next = if let Some(q) = &term {
        if let Some(folder) = folders.iter().find(|f| {
            if f.len() == 1 {
                q.starts_with(&f.to_ascii_lowercase())
            } else {
                q.split_whitespace().any(|part| part == f.as_str())
            }
        }) {
            let dir = format!("{root}{folder}/");
            entries.extend(
                directory(&dir)?
                    .dirs
                    .iter()
                    .map(|name| format!("{dir}{name}/")),
            );
        }
        page < (ROOTS.len() as u32)
    } else {
        if offset >= direct {
            let Some(folder) = folders.get(offset - direct) else {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            };
            let dir = format!("{root}{folder}/");
            entries = directory(&dir)?
                .dirs
                .iter()
                .map(|name| format!("{dir}{name}/"))
                .collect();
        } else {
            entries = entries.into_iter().skip(offset * 64).take(64).collect();
        }
        offset + 1 < direct + folders.len()
    };
    let books = entries
        .into_iter()
        .filter_map(|path| {
            let title = display(identify(&path).ok()?);
            if term
                .as_ref()
                .is_some_and(|q| !title.to_ascii_lowercase().contains(q))
            {
                return None;
            }
            Some(BookItem {
                key: format!("{}/{path}", ORIGINS[0]),
                title,
                author: None,
                cover_url: None,
            })
        })
        .take(128)
        .collect();
    Ok(BookPage {
        books,
        has_next_page: next,
    })
}

fn details(key: &str, id: &str) -> Result<BookDetails, Failure> {
    let path = key
        .strip_prefix(ORIGINS[0])
        .and_then(|v| v.strip_prefix('/'))
        .ok_or(Failure::Permission)?;
    let files = directory(path)?;
    if files.files.is_empty() && files.dirs.is_empty() {
        return Err(Failure::Unavailable);
    }
    let genre = ROOTS
        .iter()
        .position(|s| path.starts_with(s))
        .map(|i| SECTIONS[i].1.to_owned());
    Ok(BookDetails {
        key: key.into(),
        title: display(id),
        author: None,
        cover_url: None,
        description: None,
        status: None,
        genres: genre.into_iter().collect(),
    })
}

fn numbers(name: &str) -> Option<(u32, u32)> {
    let name = name.to_ascii_lowercase();
    for raw in name.split(['.', '_', ' ']) {
        let Some((a, b)) = raw.strip_prefix('s').and_then(|s| s.split_once('e')) else {
            continue;
        };
        let season = a.parse::<u32>().ok()?;
        let number = b.parse::<u32>().ok()?;
        if (1..=9999).contains(&season) && (1..=999_999).contains(&number) {
            return Some((season, number));
        }
    }
    None
}

fn track(path: &str, file: &str, index: usize) -> Track {
    let format = file
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    let quality = display(file)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|s| {
            s.strip_suffix('p').is_some_and(|v| {
                (3..=4).contains(&v.len()) && v.bytes().all(|n| n.is_ascii_digit())
            })
        })
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{} {}", format.to_ascii_uppercase(), index + 1));
    let mut track = Track::file(
        &format!("file-{index}"),
        "video",
        &quality,
        format!("{}/{path}{file}", ORIGINS[0]),
    );
    track.format = Some(format);
    track.seekable = true;
    track
}

fn movie(key: &str, files: &[&str]) -> Result<Page, Failure> {
    let mut seen = BTreeSet::new();
    let tracks: Vec<_> = files
        .iter()
        .filter(|s| seen.insert(**s))
        .take(16)
        .enumerate()
        .map(|(i, s)| track(key, s, i))
        .collect();
    if tracks.is_empty() {
        return Err(Failure::Unavailable);
    }
    let e = Edition::movie();
    let part = e.part(
        "film",
        &display(identify(key)?),
        vec![e.segment("main", tracks)],
    );
    Ok(e.work(key, &catalog::label(key), vec![part]).into())
}

fn index(req: &Request, _: &str) -> Result<Page, Failure> {
    let key = &req.work_key;
    let content = directory(key)?;
    if kind(key) == "movie" {
        if req.cursor.is_some() {
            return Err(Failure::Stale);
        }
        return movie(
            key,
            &content.files.iter().map(String::as_str).collect::<Vec<_>>(),
        );
    }
    let edition = if kind(key) == "anime" {
        Edition::anime()
    } else {
        Edition::series()
    };
    let mut dirs = content.dirs;
    if !content.files.is_empty() {
        dirs.push(String::new());
    }
    let mut pos = match req.cursor.as_deref() {
        None => 0,
        Some(c) => c
            .parse::<usize>()
            .ok()
            .filter(|i| *i > 0 && *i < dirs.len())
            .ok_or(Failure::Stale)?,
    };
    for _ in 0..3 {
        let name = dirs.get(pos).ok_or(Failure::Unavailable)?;
        let path = if name.is_empty() {
            key.to_owned()
        } else {
            format!("{key}{name}/")
        };
        let files = if name.is_empty() {
            content.files.clone()
        } else {
            directory(&path)?.files
        };
        pos += 1;
        if files.is_empty() {
            continue;
        }
        let mut by_episode: BTreeMap<_, Vec<Track>> = BTreeMap::new();
        for file in &files {
            let Some(pair) = numbers(file) else {
                continue;
            };
            let tracks = by_episode.entry(pair).or_default();
            if tracks.len() < 16 {
                tracks.push(track(&path, file, tracks.len()));
            }
        }
        if by_episode.is_empty() {
            continue;
        }
        if by_episode.len() > 256 {
            return Err(Failure::InvalidResponse);
        }
        let mut groups = BTreeMap::new();
        let mut parts = Vec::new();
        for ((s, n), tracks) in by_episode {
            let group = groups
                .entry(s)
                .or_insert_with(|| season(&format!("season-{s}"), &format!("Season {s}"), Some(s)));
            parts.push(edition.part_in(
                group,
                &format!("s{s}-e{n}"),
                &format!("Episode {n}"),
                Some(&n.to_string()),
                vec![edition.segment("main", tracks)],
            ));
        }
        let mut work = edition.work(key, &catalog::label(key), parts);
        work.collections = groups.into_values().collect();
        return Ok(Page {
            work,
            next_cursor: (pos < dirs.len()).then(|| pos.to_string()),
        });
    }
    Err(Failure::Unavailable)
}
