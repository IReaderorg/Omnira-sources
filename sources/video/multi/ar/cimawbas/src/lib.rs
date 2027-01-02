// SPDX-License-Identifier: Apache-2.0
//! Cimawbas public watch IDs and explicitly linked season categories.
//! Never infer a show from a similar title, panel index or search result.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;

#[path = "../../egydead/src/sites.rs"]
pub mod sites;
use arabic::{compatible, coordinate, episode, season};
use omnira_regional_video::{
    Guest, Site,
    web::{self, Episode, Hosted, Result, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use omnira_source_sdk::{
    content::{Page, Request},
    templates::media::Edition,
};
use std::collections::{BTreeMap, BTreeSet};

struct Registration;

fn code(value: &str) -> Option<&str> {
    ((1..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then_some(value)
}

fn vid(path: &str) -> Option<&str> {
    let value = path
        .strip_prefix("watch.php?vid=")
        .or_else(|| path.strip_prefix("movie/"))?;
    code(value)
}

fn category(path: &str) -> Option<String> {
    let raw = category_parameter(path)?;
    let name = web::form_value(&raw)?;
    (name.len() <= 240
        && !name.is_empty()
        && name == name.trim()
        && !arabic::blocked(&name)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ')))
    .then_some(name)
}

fn category_parameter(path: &str) -> Option<String> {
    let (raw, stable) = if let Some(raw) = path.strip_prefix("category.php?cat=") {
        (raw, false)
    } else {
        (path.strip_prefix("category/")?, true)
    };
    let mut value = String::with_capacity(raw.len());
    let mut bytes = raw.bytes();
    while let Some(byte) = bytes.next() {
        if stable && byte == b'~' {
            let hi = bytes.next()?;
            let lo = bytes.next()?;
            if !hi.is_ascii_hexdigit() || !lo.is_ascii_hexdigit() {
                return None;
            }
            value.push('%');
            value.push(char::from(hi));
            value.push(char::from(lo));
        } else if stable && byte == b'%' {
            return None;
        } else {
            value.push(char::from(byte));
        }
    }
    if value.is_empty()
        || value.len() > 384
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"%-_+".contains(&c))
    {
        return None;
    }
    let name = web::form_value(&value)?;
    if name.len() > 240
        || name.is_empty()
        || name != name.trim()
        || arabic::blocked(&name)
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        || stable && raw.len() > 224
    {
        return None;
    }
    Some(value)
}

fn stable_key(path: &str) -> Option<String> {
    if let Some(id) = path.strip_prefix("watch.php?vid=").and_then(code) {
        return Some(format!("movie/{id}"));
    }
    path.strip_prefix("category.php?cat=")?;
    let parameter = category_parameter(path)?;
    if parameter.len() > 224 {
        return None;
    }
    Some(format!("category/{}", parameter.replace('%', "~")))
}

fn request_url(key: &str) -> Result<String> {
    let url = if let Some(id) = key.strip_prefix("movie/").and_then(code) {
        format!("{}/watch.php?vid={id}", Registration::BASE)
    } else if key.starts_with("category/") {
        let value = category_parameter(key).ok_or(Failure::Permission)?;
        format!("{}/category.php?cat={value}", Registration::BASE)
    } else {
        return Err(Failure::Permission);
    };
    Ok(url.replace('+', "%20"))
}

fn series(title: &str) -> bool {
    ["مسلسل", "الموسم", "حلقة", "انمي", "أنمي"]
        .iter()
        .any(|s| title.contains(s))
        || coordinate(title).is_some()
}

fn catalog(url: &str, page: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut out = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        &body,
        "ul.pm-ul-browse-videos > li,ul#pm-grid > li",
        &[
            ("div.caption h3 a[href],a.postInner[href]", "href"),
            ("div.caption h3 a[href],a.postInner[href]", "title"),
            ("div.title,div.caption h3", ""),
            ("a[href*='watch.php']", "href"),
            ("a.postInner[href],a[href*='watch.php']", ""),
            ("img", "src"),
            ("img", "data-src"),
            ("div.ribon span.hot", ""),
        ],
        256,
    )? {
        let Some(url) = field(&row, 0).or_else(|| field(&row, 3)) else {
            continue;
        };
        let Some(path) = web::path::<Registration>(url) else {
            continue;
        };
        let Some(title) = field(&row, 1)
            .or_else(|| field(&row, 2))
            .or_else(|| field(&row, 4))
        else {
            continue;
        };
        if arabic::blocked(title)
            || vid(path).is_some()
                && (series(title) || field(&row, 7).is_some_and(|s| s.contains("مكتمل")))
        {
            continue;
        }
        if let Some(mut item) =
            web::item::<Registration>(path, title, field(&row, 5).or_else(|| field(&row, 6)))
            && let Some(key) = stable_key(path)
        {
            item.key = key;
            if seen.insert(item.key.clone()) {
                out.books.push(item);
            }
        }
    }
    if let Some(n) = page {
        out.has_next_page = !out.books.is_empty()
            && web::rows(&body, "ul.pagination a[href]", &[("", "href")], 64)?
                .iter()
                .filter_map(|r| field(r, 0))
                .any(|href| {
                    href.split(['?', '&'])
                        .filter_map(|v| v.strip_prefix("page="))
                        .filter_map(arabic::digits)
                        .any(|p| p > n)
                });
    }
    Ok(out)
}

fn episodes(path: &str, body: &str, title: &str) -> Result<Vec<Episode>> {
    let cat = category(path).ok_or(Failure::Permission)?;
    let group = compatible(season(&cat), season(title))?;
    let mut seen = BTreeSet::new();
    let mut episodes: BTreeMap<(Option<u32>, u32), Episode> = BTreeMap::new();
    let selector = concat!(
        "ul.pm-ul-browse-videos > li a[href*='watch.php'],ul#pm-grid > li a[href*='watch.php'],",
        ".AiredEPS a[href*='watch.php'],.SeasonsEpisodes a[href*='watch.php'],",
        ".SeasonsEpisodesMain .tabcontent a[href*='watch.php'],",
        ".SeasonsEpisodesMains .tabcontent a[href*='watch.php']"
    );
    for row in web::rows(
        body,
        selector,
        &[
            ("", "href"),
            ("", "title"),
            ("div.title", ""),
            ("", ""),
            ("div.topSpan2", ""),
        ],
        512,
    )? {
        let Some(id) = field(&row, 0)
            .and_then(web::path::<Registration>)
            .and_then(vid)
        else {
            continue;
        };
        let Some(label) = field(&row, 1)
            .or_else(|| field(&row, 2))
            .or_else(|| field(&row, 3))
            .filter(|s| !arabic::blocked(s) && s.len() <= 512)
        else {
            continue;
        };
        let Some(n) = episode(label) else { continue };
        let season = compatible(
            group,
            compatible(season(label), field(&row, 4).and_then(season))?,
        )?;
        let target = if let Some(s) = season {
            format!("s{s}e{n}/{id}")
        } else {
            format!("e{n}/{id}")
        };
        if let Some(prior) = episodes.get(&(season, n)) {
            if prior.target != target {
                return Err(Failure::Stale);
            }
            continue;
        }
        if !seen.insert(id.to_owned()) {
            return Err(Failure::Stale);
        }
        episodes.insert(
            (season, n),
            Episode {
                target,
                title: label.to_owned(),
                number: Some(n),
                season: season.map(|s| (s, format!("الموسم {s}"))),
            },
        );
    }
    Ok(episodes.into_values().collect())
}

fn selection(target: &str) -> Option<(&str, &str)> {
    let (tag, id) = target.split_once('/')?;
    if tag == "film"
        || coordinate(tag).is_some_and(|(s, e)| tag == format!("s{s}e{e}"))
        || tag
            .strip_prefix('e')
            .and_then(arabic::digits)
            .is_some_and(|e| tag == format!("e{e}"))
    {
        return Some((tag, code(id)?));
    }
    None
}

impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.cimawbas";
    const KEY: &'static str = "cimawbas";
    const NAME: &'static str = "سيما وبس";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://vid.mycima.cc";
    const INFO: &'static str = "ابحث عن الأفلام وصفحات المواسم التي تتيح ملفات فيديو مباشرة.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "أحدث الأفلام"),
        ("series", "المسلسلات"),
        ("popular", "الأكثر مشاهدة"),
        ("new", "جديد الموقع"),
    ];

    fn catalog_path(raw: &str) -> Result<&str> {
        Self::kind(raw)?;
        Ok(raw)
    }

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let route = match section {
            "latest" => "movies",
            "series" => "all-series",
            "popular" => "topvideos",
            "new" => "newvideos",
            _ => return Err(Failure::Unsupported),
        };
        catalog(
            &format!("{}/{route}.php?&page={page}", Self::BASE),
            Some(page),
        )
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let search = web::query(&format!("{}/search.php", Self::BASE), "keywords", query)?;
        catalog(&search.replace('+', "%20"), None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if vid(path).is_some() {
            return Ok("movie");
        }
        category(path).map(|_| "series").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("h1[itemprop=name],h1", ""),
                ("[itemprop=description],div.pm-video-description", ""),
                ("meta[itemprop=thumbnailUrl]", "content"),
                ("title", ""),
                ("meta[property='og:image']", "content"),
            ],
            Some("a[href*='category.php'],a[href*='tag.php']"),
        )?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|s| arabic::blocked(s)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        if let Some(id) = vid(path) {
            if series(&info.title)
                || !web::rows(
                    body,
                    ".SeasonsBox,.AiredEPS,.SeasonsEpisodes",
                    &[("", "id")],
                    1,
                )?
                .is_empty()
            {
                return Err(Failure::Stale);
            }
            return Ok(vec![Episode {
                target: format!("film/{id}"),
                title: info.title,
                number: None,
                season: None,
            }]);
        }
        episodes(path, body, &info.title)
    }

    fn playable(target: &str) -> bool {
        selection(target).is_some()
    }

    const STEPS: Option<web::steps::Handler> = Some(stepped);

    fn step_path(target: &str, path: &str) -> bool {
        let Some((_, id)) = selection(target) else {
            return false;
        };
        let Some((script, value)) = path.split_once("?vid=") else {
            return false;
        };
        matches!(script, "watch.php" | "play.php" | "downloads.php") && value == id
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        selected(req, edition, target, false, |path| {
            web::fetch::<Self>(&format!("{}/{path}", Self::BASE))
        })
    }
}

fn stepped(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    pages: &mut web::steps::Pages,
) -> Result<Page> {
    selected(req, edition, target, true, |path| pages.get(path))
}

// Host work keys contain only canonical provider IDs. Query URLs are rebuilt
// from those IDs at the first-party request boundary.
struct Reader;

impl Site for Reader {
    const ID: &'static str = Registration::ID;
    const NAME: &'static str = Registration::NAME;
    const LANG: &'static str = Registration::LANG;
    const BASE: &'static str = Registration::BASE;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn kind(path: &str) -> Result<&'static str> {
        Registration::kind(path)
    }

    fn list(id: &str, page: u32) -> Result<BookPage> {
        Registration::list(id, page)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        Registration::search(query, page)
    }

    fn details(key: &str) -> Result<BookDetails> {
        let body = web::fetch::<Registration>(&request_url(key)?)?;
        let mut details = Registration::details(key, &body)?;
        details.key = key.to_owned();
        Ok(details)
    }

    fn episodes(request: &Request) -> Result<Page> {
        let body = web::fetch::<Registration>(&request_url(&request.work_key)?)?;
        Registration::episode_page(request, &body)
    }

    fn links(request: &Request, handle: &str, provider: &str) -> Result<Page> {
        Hosted::<Registration>::links(request, handle, provider)
    }
}

fn play_link(next: &str, id: &str) -> Result<()> {
    let local = if let Some(absolute) = next.strip_prefix(Registration::BASE) {
        absolute.strip_prefix('/').ok_or(Failure::Permission)?
    } else {
        next.strip_prefix('/').unwrap_or(next)
    };
    if local != format!("play.php?vid={id}") {
        return Err(Failure::Stale);
    }
    Ok(())
}

fn same_item(tag: &str, row: &web::Row) -> bool {
    use omnira_regional_video::episode::filename;
    same_labels(
        tag,
        &[
            field(row, 1).unwrap_or_default(),
            field(row, 2).unwrap_or_default(),
            filename(field(row, 0).unwrap_or_default()),
        ],
    )
}

fn same_labels(tag: &str, hints: &[&str]) -> bool {
    use omnira_regional_video::episode::{agrees, explicit};
    let Some(scope) = explicit(tag) else {
        return false;
    };
    if tag == "film" {
        return hints
            .iter()
            .all(|hint| explicit(hint) == Some((None, None)));
    }
    // An episode-only handle cannot choose between two published seasons.
    agrees(scope, hints)
        && (scope.0.is_some()
            || hints.iter().all(|hint| {
                explicit(hint).is_some_and(|(s, _)| s.is_none()) && season(hint).is_none()
            }))
        && hints
            .iter()
            .all(|hint| compatible(scope.0, season(hint)).is_ok())
}

// A data-embed may contain a literal iframe, never an instruction to
// navigate. The frame URL still goes through sites::registered. Neither
// the player origin nor any of the media origins is requested here.
fn frame_literal(raw: &str) -> bool {
    if raw.len() > 4096 {
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    let Some(tag) = lower
        .strip_prefix("<iframe")
        .and_then(|v| v.strip_suffix("</iframe>"))
    else {
        return false;
    };
    let Some(attrs) = tag.trim_end().strip_suffix('>') else {
        return false;
    };
    attrs.starts_with(char::is_whitespace)
        && !attrs.contains(['<', '>'])
        && !attrs.contains("javascript:")
        && !attrs.contains("srcdoc")
        && !attrs.split_ascii_whitespace().any(|s| s.starts_with("on"))
}

fn merge_frame(mut outer: web::Row, inner: &web::Row) -> Option<web::Row> {
    let url = field(inner, 0)?.strip_prefix("https://")?;
    if url.is_empty() || outer.len() != 7 || inner.len() != 7 {
        return None;
    }
    outer[0].clone_from(&inner[0]);
    for i in 1..6 {
        if outer[i].is_none() {
            outer[i].clone_from(&inner[i]);
        }
    }
    let mut expires = None;
    for value in [field(&outer, 6), field(inner, 6)].into_iter().flatten() {
        let timestamp = value.parse::<u64>().ok()?;
        expires = Some(expires.map_or(timestamp, |n: u64| n.min(timestamp)));
    }
    outer[6] = expires.map(|v| v.to_string());
    Some(outer)
}

fn embeds(body: &str, tag: &str) -> Result<Vec<web::Row>> {
    let mut files = Vec::new();
    let mut fragments = 0;
    for row in sites::controls(body, "[data-embed]", "data-embed")? {
        let Some(raw) = field(&row, 0) else { continue };
        if !same_item(tag, &row) {
            continue;
        }
        if raw.starts_with("https://") {
            files.push(row);
        } else if fragments < 16 && frame_literal(raw) {
            fragments += 1;
            let inner = match sites::controls(raw, "iframe[src]", "src") {
                Ok(inner) => inner,
                Err(Failure::InvalidResponse) => continue,
                Err(error) => return Err(error),
            };
            if let [frame] = inner.as_slice()
                && same_item(tag, frame)
                && let Some(file) = merge_frame(row, frame)
            {
                files.push(file);
            }
        }
    }
    Ok(files)
}

fn selected(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    stepped: bool,
    mut read: impl FnMut(&str) -> Result<String>,
) -> Result<Page> {
    let (tag, id) = selection(target).ok_or(Failure::Permission)?;
    if req.extraction()?.1.is_some()
        || edition.work_kind != if tag == "film" { "movie" } else { "series" }
    {
        return Err(Failure::Permission);
    }
    let path = format!("watch.php?vid={id}");
    let body = read(&path)?;
    let info = Registration::details(&path, &body)?;
    if tag == "film" {
        if series(&info.title) {
            return Err(Failure::Stale);
        }
    } else {
        let n = tag.rsplit_once('e').and_then(|(_, n)| arabic::digits(n));
        if episode(&info.title) != n {
            return Err(Failure::Stale);
        }
        compatible(season(tag), season(&info.title))?;
    }
    let qualified = if stepped && tag.starts_with('e') {
        season(&info.title).map(|s| format!("s{s}{tag}"))
    } else {
        None
    };
    let tag = qualified.as_deref().unwrap_or(tag);
    if stepped && !same_labels(tag, &[&info.title]) {
        return Err(Failure::Stale);
    }
    for row in web::rows(&body, "a.xtgo[href]", &[("", "href")], 4)? {
        if let Some(next) = field(&row, 0) {
            play_link(next, id)?;
        }
    }
    let mut files = if stepped {
        embeds(&body, tag)?
    } else {
        let mut rows = sites::controls(&body, "[data-embed]", "data-embed")?;
        rows.retain(|row| field(row, 0).is_some_and(|raw| raw.starts_with("https://")));
        rows
    };
    let download = format!("downloads.php?vid={id}");
    let url = format!("{}/{download}", Registration::BASE);
    if stepped
        && sites::controls(&body, "a.xtgo[href]", "href")?
            .iter()
            .any(|row| {
                same_item(tag, row) && field(row, 0).is_some_and(|href| play_link(href, id).is_ok())
            })
    {
        // The inline picker and the explicit fallback share a video ID.
        // Evaluate candidates locally so an unknown frame does not mask
        // the published fallback. This does not invoke an extractor.
        let fallback = files.is_empty()
            || match sites::registered(req, edition, &url, files.clone()) {
                Ok(_) => false,
                Err(Failure::Unavailable) => true,
                Err(error) => return Err(error),
            };
        if fallback {
            match read(&format!("play.php?vid={id}")) {
                Ok(player) => {
                    for row in web::rows(&player, "h1[itemprop=name]", &[("", "")], 2)? {
                        if let Some(title) = field(&row, 0)
                            && (arabic::blocked(title) || !same_labels(tag, &[title]))
                        {
                            return Err(Failure::Stale);
                        }
                    }
                    match embeds(&player, tag) {
                        Ok(extra) => files.extend(extra),
                        Err(Failure::InvalidResponse) => {}
                        Err(error) => return Err(error),
                    }
                }
                Err(error) if web::steps::missing(&error) => {}
                Err(error) => return Err(error),
            }
        }
    }
    match read(&download) {
        Ok(body) => {
            for selector in [
                "ul.downloadlist a[href]",
                "div#pm-download a[href]",
                "a.download-btn[href]",
            ] {
                match sites::controls(&body, selector, "href") {
                    Ok(rows) => files.extend(
                        rows.into_iter()
                            .filter(|row| !stepped || same_item(tag, row)),
                    ),
                    Err(Failure::InvalidResponse) if stepped => continue,
                    Err(error) => return Err(error),
                }
            }
        }
        Err(Failure::Unavailable) if !files.is_empty() => {}
        Err(error) if stepped && !files.is_empty() && web::steps::missing(&error) => {}
        Err(error) => return Err(error),
    }
    sites::registered(req, edition, &url, files)
}

omnira_source_sdk::export_extended_source!(Guest<Reader, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_provider_keys_reconstruct_canonical_first_party_routes() {
        assert_eq!(
            stable_key("category.php?cat=Quiet-River-S02").as_deref(),
            Some("category/Quiet-River-S02")
        );
        assert_eq!(
            stable_key("watch.php?vid=Film99").as_deref(),
            Some("movie/Film99")
        );
        assert_eq!(
            request_url("category/Quiet+River+S02").unwrap(),
            "https://vid.mycima.cc/category.php?cat=Quiet%20River%20S02"
        );
        assert_eq!(
            request_url("category/~D8~AA~D8~AC~D8~B1~D8~A8~D8~A9").unwrap(),
            "https://vid.mycima.cc/category.php?cat=%D8%AA%D8%AC%D8%B1%D8%A8%D8%A9"
        );
        assert_eq!(
            request_url("movie/Film99").unwrap(),
            "https://vid.mycima.cc/watch.php?vid=Film99"
        );
        for key in [
            "category/../foreign",
            "category/%41",
            "movie/Film99?next=https://foreign.invalid",
            "movie/a/b",
            "https://foreign.invalid/watch.php?vid=Film99",
        ] {
            assert!(request_url(key).is_err(), "{key}");
        }
    }

    #[test]
    fn selected_steps_bind_script_and_exact_public_video_id() {
        let target = "s2e7/Ab7";
        for script in ["watch", "play", "downloads"] {
            assert!(Registration::step_path(
                target,
                &format!("{script}.php?vid=Ab7")
            ));
        }
        for path in [
            "play.php?vid=ab7",
            "watch.php?vid=Ab7&vid=x",
            "other.php?vid=Ab7",
            "//other.invalid/play.php?vid=Ab7",
            "downloads.php?vid=Ab7#x",
        ] {
            assert!(!Registration::step_path(target, path));
        }
        assert!(play_link("/play.php?vid=Ab7", "Ab7").is_ok());
        assert!(play_link("/play.php?vid=Ab8", "Ab7").is_err());
        assert!(same_labels("s2e7", &["Episode 7", "1080p"]));
        assert!(!same_labels("s2e7", &["S1E7"]));
        assert!(!same_labels("e7", &["Episode 8"]));
        assert!(!same_labels("e7", &["S2E7"]));
        assert!(!same_labels("film", &["S1E7"]));
    }

    #[test]
    fn only_one_literal_frame_and_earliest_expiry_survive() {
        assert!(frame_literal(
            "<iframe src='https://player.invalid/file'></iframe>"
        ));
        for html in [
            "<iframe srcdoc='text'></iframe>",
            "<iframe onload='event' src='https://player.invalid/file'></iframe>",
            "<iframe src='a'></iframe><iframe src='b'></iframe>",
            "<script>text</script><iframe src='a'></iframe>",
        ] {
            assert!(!frame_literal(html));
        }
        let mut outer = vec![None; 7];
        outer[1] = Some("720p".into());
        outer[6] = Some("240".into());
        let mut inner = vec![None; 7];
        inner[0] = Some("https://player.invalid/file".into());
        inner[6] = Some("120".into());
        let file = merge_frame(outer, &inner).expect("scoped frame");
        assert_eq!(field(&file, 0), Some("https://player.invalid/file"));
        assert_eq!(field(&file, 1), Some("720p"));
        assert_eq!(field(&file, 6), Some("120"));
    }
}
