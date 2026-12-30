// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Profile, Site, clean,
    episodes::{CaptionField, Numbers, Video},
    thumbnail, title,
};
use europe_video::{Fail, Result, decode, get};
use omnira_source_sdk::{host::html::Node, protocol::BookDetails};
use serde::Deserialize;
use std::collections::BTreeSet;
use video_listings::{Entries, ListingDetails};

fn first(doc: &Node, selector: &str) -> Result<Option<Node>> {
    doc.select_first(selector)
        .map_err(|_| Fail::InvalidResponse)
}

fn attr(doc: &Node, selector: &str, key: &str) -> Result<Option<String>> {
    Ok(first(doc, selector)?.and_then(|n| n.attr(key)))
}

fn imdb(link: &str) -> Option<&str> {
    let tail = ["https://www.imdb.com/title/", "https://imdb.com/title/"]
        .iter()
        .find_map(|prefix| link.strip_prefix(prefix))?;
    let id = tail.split(['/', '?', '#']).next()?;
    let digits = id.strip_prefix("tt")?;
    ((7..=10).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

#[derive(Deserialize)]
struct Cinemeta {
    meta: Meta,
}

#[derive(Deserialize)]
struct Meta {
    id: String,
    imdb_id: Option<CaptionField<String>>,
    #[serde(rename = "type")]
    media_type: Option<String>,
    name: Option<String>,
    description: Option<String>,
    genre: Option<Vec<String>>,
    genres: Option<Vec<String>>,
    videos: Option<Vec<Video>>,
}

pub(super) struct CaptionIds {
    pub(super) imdb: String,
    pub(super) parts: BTreeSet<String>,
}

fn article_imdb(link: &str) -> Option<&str> {
    let id = imdb(link)?;
    let (_, path) = link.split_once("/title/")?;
    (path.strip_suffix('/').unwrap_or(path) == id && id.bytes().any(|b| matches!(b, b'1'..=b'9')))
        .then_some(id)
}

// These profiles have no metadata-service grant. Accept only an explicit
// title reference inside the article, never visit that link or search by name.
fn article_captions(
    profile: Profile,
    doc: &Node,
    entries: &Entries,
    coordinates: &Numbers,
) -> Option<CaptionIds> {
    let selector = match profile {
        Profile::Bolly => r#"div.imdb_left > a[href*="imdb.com/title/"]"#,
        Profile::Drive => r#"main > p > a[href*="imdb.com/title/"]"#,
        Profile::Mod => r#"div.thecontent > p > a[href*="imdb.com/title/"]"#,
        Profile::Vega => return None,
    };
    let node = first(doc, selector).ok()??;
    if profile != Profile::Bolly && !node.text().trim().eq_ignore_ascii_case("IMDb") {
        return None;
    }
    let href = node.attr("href")?;
    let id = article_imdb(&href)?;
    if doc.select(r#"a[href*="imdb.com/title/"]"#).ok()?.len() != 1 {
        return None;
    }
    let parts = match entries {
        Entries::Film(key) => BTreeSet::from([key.clone()]),
        Entries::Series(_) => coordinates.explicit_caption_parts(),
    };
    Some(CaptionIds {
        imdb: id.to_owned(),
        parts,
    })
}

impl Meta {
    // A details card can tolerate absent fields; a third-party lookup cannot.
    // Only accept the unique article link verified by the Cinemeta response.
    fn caption_ids(
        &self,
        mut links: impl Iterator<Item = Option<String>>,
        coordinates: &Numbers,
    ) -> Option<CaptionIds> {
        if imdb(&links.next()??)? != self.id
            || links.next().is_some()
            || self
                .imdb_id
                .as_ref()
                .is_some_and(|value| !value.matches(&self.id))
        {
            return None;
        }
        Some(CaptionIds {
            imdb: self.id.clone(),
            parts: self.caption_parts(coordinates)?,
        })
    }

    fn caption_parts(&self, coordinates: &Numbers) -> Option<BTreeSet<String>> {
        Some(match self.media_type.as_deref()? {
            "movie" => BTreeSet::from(["film".into()]),
            "series" => {
                let mut valid = BTreeSet::new();
                let mut invalid = BTreeSet::new();
                for video in self.videos.as_ref()? {
                    let Some((key, exact)) = coordinates.caption_key(video, &self.id) else {
                        continue;
                    };
                    if !exact || !valid.insert(key.clone()) {
                        invalid.insert(key);
                    }
                }
                valid.retain(|key| !invalid.contains(key));
                valid
            }
            _ => return None,
        })
    }
}

fn metadata(body: &str, id: &str, kind: &str) -> Result<Meta> {
    let response: Cinemeta = decode(body)?;
    let meta = response.meta;
    if meta.id != id
        || meta
            .media_type
            .as_deref()
            .is_some_and(|value| value != kind)
    {
        return Err(Fail::Stale);
    }
    Ok(meta)
}

fn vega_meta<S: Site>(doc: &Node, series: bool) -> Result<Option<Meta>> {
    // Only Vega and its direct subclass use the public Cinemeta API.
    // Never follow article hrefs, reuse configured add-ons or infer an ID.
    if S::PROFILE != Profile::Vega {
        return Ok(None);
    }
    let href = attr(doc, r#"a[href*="imdb.com/title/"]"#, "href")?;
    let Some(id) = href.as_deref().and_then(imdb) else {
        return Ok(None);
    };
    let kind = if series { "series" } else { "movie" };
    let root = S::ORIGINS.get(1).ok_or(Fail::Permission)?;
    let body = match get(&format!("{root}/meta/{kind}/{id}.json")) {
        Err(Fail::Removed) => return Ok(None),
        result => result?,
    };
    metadata(&body, id, kind).map(Some)
}

fn vega_summary(doc: &Node) -> Result<Option<String>> {
    let rows = doc
        .select("h3, h3 + p")
        .map_err(|_| Fail::InvalidResponse)?;
    if rows.len() > 512 {
        return Err(Fail::InvalidResponse);
    }
    let mut plot = false;
    for row in rows {
        let value = row.text();
        if plot && row.outer_html().starts_with("<p") {
            return Ok(clean(&value, 4096));
        }
        plot = value.to_ascii_lowercase().contains("synopsis/plot");
    }
    Ok(None)
}

pub(super) fn load<S: Site>(url: &str, body: &str) -> Result<ListingDetails> {
    let doc = Node::parse(body).map_err(|_| Fail::InvalidResponse)?;
    Ok(parse::<S>(url, &doc, true, false)?.0)
}

pub(super) fn parse<S: Site>(
    url: &str,
    doc: &Node,
    enrich: bool,
    captions: bool,
) -> Result<(ListingDetails, Option<CaptionIds>)> {
    let profile = S::PROFILE;
    let label = if profile == Profile::Mod {
        attr(doc, r#"meta[property="og:title"]"#, "content")?
    } else {
        first(doc, "title")?.map(|n| n.text())
    };
    let label = label
        .as_deref()
        .and_then(title)
        .ok_or(Fail::InvalidResponse)?;
    let image = match profile {
        Profile::Bolly | Profile::Mod => attr(doc, r#"meta[property="og:image"]"#, "content")?,
        Profile::Drive => attr(doc, "main > p > img", "src")?,
        Profile::Vega => attr(doc, "p > img", "src")?,
    };
    // A 200 response with a title alone is not evidence of a movie.
    // Require one of the detail fields actually read by this site.
    let detail_selector = match profile {
        Profile::Bolly => {
            "span#summary, div.imdb_left > a, a.maxbutton-download-links, a.dl, a.btnn"
        }
        Profile::Mod => {
            "div.thecontent, div.imdbwp__teaser, a.maxbutton-episode-links, .maxbutton-g-drive, .maxbutton-af-download"
        }
        Profile::Drive => r#"h5 > a, a[href*="imdb.com/title/"]"#,
        Profile::Vega => {
            r#"h3 > span, a[href*="imdb.com/title/"], main > h3 + p > a, main > h5 + p > a"#
        }
    };
    if image.as_deref().is_none_or(|s| s.trim().is_empty())
        && first(doc, detail_selector)?.is_none()
    {
        return Err(Fail::InvalidResponse);
    }
    let mut synopsis = match profile {
        Profile::Bolly => first(doc, "span#summary")?.and_then(|n| clean(&n.text(), 4096)),
        Profile::Mod => first(doc, "div.imdbwp__teaser")?.and_then(|n| clean(&n.text(), 4096)),
        Profile::Vega => vega_summary(doc)?,
        Profile::Drive => None,
    };

    let css = match profile {
        Profile::Bolly => "h3, h4, h5, a.maxbutton-download-links, a.dl, a.btnn",
        Profile::Mod => {
            "div.thecontent h3, div.thecontent h4, div.thecontent h5, a.maxbutton-episode-links, .maxbutton-g-drive, .maxbutton-af-download"
        }
        Profile::Drive => "h3, h4, h5",
        Profile::Vega => "main > h3, main > h5, main > h3 + p > a, main > h5 + p > a",
    };
    let headings = doc.select(css).map_err(|_| Fail::InvalidResponse)?;
    if headings.len() > 512 {
        return Err(Fail::InvalidResponse);
    }
    let mut coordinates = Numbers::default();
    coordinates.observe(&label)?;
    let lower_title = label.to_ascii_lowercase();
    let mut series = lower_title.contains("series")
        || url.contains("/web-series/")
        || (profile == Profile::Drive && lower_title.contains("episode"));
    if profile == Profile::Mod
        && let Some(main) = first(doc, "div.thecontent")?
    {
        series |= main.text().to_ascii_lowercase().contains("season");
    }
    for row in headings {
        let value = row.text();
        if profile == Profile::Vega {
            let lower = value.to_ascii_lowercase();
            series |= [
                "series-synopsis/plot",
                "series info",
                "series synopsis/plot",
            ]
            .iter()
            .any(|marker| lower.contains(marker));
        }
        coordinates.observe(&value)?;
    }
    series |= coordinates.is_serial();
    let meta = if enrich {
        vega_meta::<S>(doc, series)?
    } else {
        None
    };
    let mut genres = Vec::new();
    let mut name = label;
    if let Some(extra) = &meta {
        if let Some(s) = extra.name.as_deref().and_then(title) {
            name = s;
        }
        if let Some(s) = extra.description.as_deref().and_then(|s| clean(s, 4096)) {
            synopsis = Some(s);
        }
        if let Some(tags) = extra.genre.as_ref().or(extra.genres.as_ref()) {
            for genre in tags.iter().take(20).filter_map(|s| clean(s, 64)) {
                if !genres.contains(&genre) {
                    genres.push(genre);
                }
            }
        }
    }
    // Expose known seasons even when numbered episodes are only behind
    // protected download buttons. A season by itself is not a video part.
    if !coordinates.seasons.is_empty() {
        let seasons = coordinates
            .seasons
            .iter()
            .map(|n| format!("S{n:02}"))
            .collect::<Vec<_>>()
            .join(", ");
        synopsis = Some(match synopsis {
            Some(text) => format!("{text}\n\n{seasons}"),
            None => seasons,
        });
    }
    let entries = if series {
        let videos = meta.as_ref().and_then(|v| v.videos.as_deref());
        Entries::Series(coordinates.entries(videos)?)
    } else {
        Entries::Film("film".into())
    };
    let binding = if !captions {
        None
    } else if profile == Profile::Vega {
        meta.as_ref().and_then(|m| {
            let links = doc.select(r#"main a[href*="imdb.com/title/"]"#).ok()?;
            m.caption_ids(links.iter().map(|node| node.attr("href")), &coordinates)
        })
    } else {
        article_captions(profile, doc, &entries, &coordinates)
    };
    Ok((
        ListingDetails {
            details: BookDetails {
                key: url.into(),
                title: name,
                author: None,
                description: synopsis,
                cover_url: image.as_deref().and_then(|s| thumbnail(S::ORIGINS[0], s)),
                genres,
                status: None,
            },
            entries,
        },
        binding,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_subtitles_need_the_canonical_title_path() {
        assert_eq!(
            article_imdb("https://www.imdb.com/title/tt1234567/"),
            Some("tt1234567")
        );
        assert_eq!(
            article_imdb("https://imdb.com/title/tt12345678"),
            Some("tt12345678")
        );
        for unrelated in [
            "http://www.imdb.com/title/tt1234567/",
            "https://notimdb.com/title/tt1234567/",
            "https://www.imdb.com/title/tt0000000/",
            "https://www.imdb.com/title/tt1234567/episodes/",
            "https://www.imdb.com/title/tt1234567/?ref=other",
        ] {
            assert_eq!(article_imdb(unrelated), None);
        }
    }

    #[test]
    fn captions_require_a_single_exact_record_for_each_episode() {
        let body = r#"{"meta":{"id":"tt1234567","type":"series","videos":[
            {"season":1,"episode":2,"id":"tt1234567:1:2","imdbSeason":1,"imdbEpisode":2},
            {"season":1,"episode":3,"id":"tt1234567:1:4"},
            {"season":1,"episode":4,"id":"tt7654321:1:4"},
            {"season":1,"episode":5,"id":"tt1234567:1:5"},
            {"season":1,"episode":5,"id":"tt1234567:1:6"},
            {"season":1,"episode":6},
            {"season":1,"episode":7,"id":7},
            {"season":0,"episode":1,"id":"tt1234567:0:1"},
            {"season":2,"episode":1,"id":"tt1234567:2:1"},
            {"season":2,"episode":1,"id":"tt1234567:2:1"},
            {"season":1,"episode":8,"id":"tt1234567:1:8"},
            {"season":1,"episode":9,"id":"tt1234567:1:9","imdbSeason":3},
            {"season":1,"episode":10,"id":"tt1234567:1:10","imdbEpisode":1},
            {"season":1,"episode":11,"id":"tt1234567:1:11","imdbEpisode":"?"}
        ]}}"#;
        let meta = metadata(body, "tt1234567", "series").expect("still displayable");
        let mut coordinates = Numbers::default();
        for line in [
            "S01E02",
            "S01E03",
            "S01E04",
            "S01E05",
            "S01E06",
            "S01E07",
            "Episode 8",
            "S01E09",
            "S01E10",
            "S01E11",
            "S02E01",
        ] {
            coordinates.observe(line).expect("article");
        }
        assert_eq!(
            meta.caption_parts(&coordinates),
            Some(BTreeSet::from(["S01E02".into()]))
        );
        let film =
            metadata(r#"{"meta":{"id":"tt1234567"}}"#, "tt1234567", "movie").expect("legacy title");
        assert!(film.caption_parts(&coordinates).is_none());
    }

    #[test]
    fn movie_captions_require_one_matching_article_link() {
        let meta = metadata(
            r#"{"meta":{"id":"tt1234567","type":"movie"}}"#,
            "tt1234567",
            "movie",
        )
        .unwrap();
        let link = Some("https://www.imdb.com/title/tt1234567/".to_owned());
        let other = Some("https://www.imdb.com/title/tt7654321/".to_owned());
        let coordinates = Numbers::default();
        let conflict = metadata(
            r#"{"meta":{"id":"tt1234567","imdb_id":"tt7654321","type":"movie"}}"#,
            "tt1234567",
            "movie",
        )
        .expect("catalog still available");
        assert!(
            conflict
                .caption_ids([link.clone()].into_iter(), &coordinates)
                .is_none()
        );
        assert!(
            meta.caption_ids([link.clone(), other.clone()].into_iter(), &coordinates)
                .is_none()
        );
        assert!(
            meta.caption_ids([other].into_iter(), &coordinates)
                .is_none()
        );
        assert!(
            meta.caption_ids([link].into_iter(), &coordinates)
                .unwrap()
                .parts
                .contains("film")
        );
    }

    #[test]
    fn external_metadata_requires_real_identity_and_matching_type() {
        assert_eq!(
            imdb("https://www.imdb.com/title/tt1234567/?ref=test"),
            Some("tt1234567")
        );
        assert_eq!(
            imdb("https://elsewhere.example/imdb.com/title/tt1234567"),
            None
        );
        assert_eq!(imdb("https://imdb.com/title/tt1234567%2Fa"), None);
        let body = r#"{"meta":{"id":"tt1234567","type":"series","name":"Story"}}"#;
        assert!(matches!(
            metadata(body, "tt7654321", "series"),
            Err(Fail::Stale)
        ));
        assert!(matches!(
            metadata(body, "tt1234567", "movie"),
            Err(Fail::Stale)
        ));
        assert_eq!(
            metadata(body, "tt1234567", "series")
                .unwrap()
                .name
                .as_deref(),
            Some("Story")
        );
    }
}
