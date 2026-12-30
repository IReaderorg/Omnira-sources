// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;

omnira_source_sdk::export_extended_source!(catalog::Video<5>);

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
    if display(s)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|t| {
            [
                "preview", "sample", "trailer", "teaser", "private", "locked", "premium",
            ]
            .iter()
            .any(|name| t.eq_ignore_ascii_case(name))
        })
    {
        return None;
    }
    Some(s)
}

struct ListingPage {
    dirs: Vec<String>,
    files: Vec<String>,
    captions: Vec<String>,
}

fn directory(path: &str) -> Result<ListingPage, Failure> {
    let body = catalog::get(&format!("{}/{path}", ORIGINS[0]))?;
    // The index supplies both folder and media controls. A file-shaped
    // name on a disabled or protected row does not make it available.
    const DENIED: &str = concat!(
        "[hidden],[disabled],[aria-disabled=true],.locked,[data-premium],[data-protected],",
        "[data-locked],[data-drm],[data-license],[data-encrypted],[data-headers],[data-cookie],",
        "[data-requires-login],[data-requires-auth]"
    );
    let link = format!("td a[href]:not({DENIED}):not(:is({DENIED}) *)");
    let rows = html_rows(&body, "tr", &[(&link, "href"), ("img[alt]", "alt")], 2048)
        .map_err(|_| Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut list = ListingPage {
        dirs: vec![],
        files: vec![],
        captions: vec![],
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
        } else if child(href) && sidecar(href).is_some() {
            list.captions.push(href.to_owned());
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
    let name = display(name).to_ascii_lowercase();
    for raw in name.split(['.', '_', ' ']) {
        let Some((a, b)) = raw.strip_prefix('s').and_then(|s| s.split_once('e')) else {
            continue;
        };
        let (Ok(season), Ok(number)) = (a.parse::<u32>(), b.parse::<u32>()) else {
            // Words such as "Series" also begin with s and contain e.
            continue;
        };
        if (1..=9999).contains(&season) && (1..=999_999).contains(&number) {
            return Some((season, number));
        }
    }
    None
}

fn quality(raw: &str) -> Option<String> {
    let label = raw.to_ascii_lowercase();
    matches!(
        label.as_str(),
        "240p" | "360p" | "480p" | "576p" | "720p" | "1080p" | "1440p" | "2160p"
    )
    .then_some(label)
}

fn sidecar(file: &str) -> Option<(&str, &str, &str)> {
    let (prefix, fmt) = file.rsplit_once('.')?;
    let (stem, lang) = prefix.rsplit_once('.')?;
    (matches!(fmt, "vtt" | "srt")
        && lang.len() == 2
        && lang.bytes().all(|c| c.is_ascii_lowercase()))
    .then_some((stem, lang, fmt))
}

fn audio(name: &str) -> Option<String> {
    let mut result = None;
    for token in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let tag = match token.to_ascii_lowercase().as_str() {
            "multi" | "dual" => return None,
            "bengali" | "bangla" => "bn",
            "english" => "en",
            "hindi" => "hi",
            "tamil" => "ta",
            "telugu" => "te",
            "japanese" => "ja",
            _ => continue,
        };
        if result.replace(tag).is_some_and(|old| old != tag) {
            return None;
        }
    }
    result.map(str::to_owned)
}

#[derive(Default)]
struct Choices {
    videos: Vec<Track>,
    captions: Vec<Track>,
}

impl Choices {
    fn add(&mut self, path: &str, file: &str, cues: &[String]) {
        let index = self.videos.len();
        if index >= 16 {
            return;
        }
        let Some((stem, ext)) = file.rsplit_once('.') else {
            return;
        };
        let name = display(stem);
        let label = name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .find_map(quality)
            .or_else(|| quality(&display(path)))
            .unwrap_or_else(|| format!("{} {}", ext.to_ascii_uppercase(), index + 1));
        let mut track = Track::file(
            &format!("file-{index}"),
            "video",
            &label,
            format!("{}/{path}{file}", ORIGINS[0]),
        );
        track.format = Some(ext.to_ascii_lowercase());
        track.language = audio(&name);
        track.seekable = true;
        self.videos.push(track);
        for cue in cues {
            if self.captions.len() >= 16 {
                break;
            }
            if let Some((base, lang, fmt)) = sidecar(cue)
                && stem == base
            {
                let key = format!("subtitle-{lang}-{fmt}");
                if !self.captions.iter().any(|t| t.key == key) {
                    self.captions
                        .push(omnira_source_sdk::templates::media::subtitle(
                            &key,
                            lang,
                            fmt,
                            format!("{}/{path}{cue}", ORIGINS[0]),
                        ));
                }
            }
        }
    }
    fn finish(mut self) -> Vec<Track> {
        self.videos.extend(self.captions);
        self.videos
    }
}

// The directory is authoritative. Only follow an advertised quality child,
// at most one level below a movie or season, within the per-call GET budget.
fn choices(
    path: &str,
    folder: &ListingPage,
    film: bool,
    remaining: &mut usize,
) -> Result<BTreeMap<(u32, u32), Choices>, Failure> {
    let mut groups = BTreeMap::new();
    let mut collect = |dir: &str, list: &ListingPage| -> Result<(), Failure> {
        for file in &list.files {
            let pair = if film {
                (0, 0)
            } else if let Some(pair) = numbers(file) {
                pair
            } else {
                continue;
            };
            groups
                .entry(pair)
                .or_insert_with(Choices::default)
                .add(dir, file, &list.captions);
            if groups.len() > 256 {
                return Err(Failure::InvalidResponse);
            }
        }
        Ok(())
    };
    collect(path, folder)?;
    for name in folder.dirs.iter().filter(|s| quality(s).is_some()) {
        if *remaining == 0 {
            break;
        }
        *remaining -= 1;
        let child = format!("{path}{name}/");
        collect(&child, &directory(&child)?)?;
    }
    Ok(groups)
}

fn movie(key: &str, folder: &ListingPage) -> Result<Page, Failure> {
    let tracks = choices(key, folder, true, &mut 3)?
        .remove(&(0, 0))
        .ok_or(Failure::Unavailable)?
        .finish();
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
        return movie(key, &content);
    }
    let edition = if kind(key) == "anime" {
        Edition::anime()
    } else {
        Edition::series()
    };
    let mut dirs: Vec<_> = content
        .dirs
        .iter()
        .filter(|s| quality(s).is_none())
        .cloned()
        .collect();
    if !content.files.is_empty() || dirs.len() != content.dirs.len() {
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
    let mut remaining = 3;
    while remaining > 0 {
        let name = dirs.get(pos).ok_or(Failure::Unavailable)?;
        let by_episode = if name.is_empty() {
            choices(key, &content, false, &mut remaining)?
        } else {
            remaining -= 1;
            let path = format!("{key}{name}/");
            choices(&path, &directory(&path)?, false, &mut remaining)?
        };
        pos += 1;
        if by_episode.is_empty() {
            continue;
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
                vec![edition.segment("main", tracks.finish())],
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
