//! GoComics.kt and Dto.kt. Only public feature runs are eligible.
use super::{COVER_HOSTS, SITE};
use mihon_flight::Models;
use mihon_illustrated::*;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::{html::Node, http},
    templates::{
        catalog::Select,
        media::{Edition, illustrated::review_origin},
    },
};
use serde_json::Value;
use std::collections::BTreeSet;

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[("English", "en"), ("Español", "es")],
};
const ART: &str = "https://assets.amuniversal.com";
const DAY: i64 = 86_400_000;

#[derive(Default)]
pub struct Provider;

fn slug(s: &str) -> ResultOf<&str> {
    if s.is_empty()
        || s.len() > 100
        || !s
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}

fn split(work: &str) -> ResultOf<(&str, &str)> {
    let (lang, id) = work.split_once('/').ok_or(DENIED)?;
    if !matches!(lang, "en" | "es") {
        return Err(DENIED.into());
    }
    Ok((lang, slug(id)?))
}

fn catalogue() -> ResultOf<(Value, HostHttpResponse)> {
    // Use the very same response for the public catalogue and the service clock.
    let mut request = HostHttpRequest::get(format!("{}/comics/a-to-z", SITE.base()));
    request.allow_redirects = false;
    request.use_cookies = false;
    request.headers.insert("rsc".into(), "1".into());
    let res = http::request(&request)?;
    if res.final_url != request.url {
        return Err(DENIED.into());
    }
    match res.status {
        200 if res.body.len() <= 2 * 1024 * 1024 => {}
        200 => return Err(LIMIT.into()),
        401 | 403 => return Err(DENIED.into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    let data = Models::rows(&res.body)?.select(|v| v.get("groupedFeatures").is_some())?;
    Ok((data, res))
}

fn text(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn names(data: &Value) -> Option<String> {
    let list = data
        .as_array()?
        .iter()
        .filter_map(|v| text(v).or_else(|| text(&v["name"])))
        .collect::<Vec<_>>();
    (!list.is_empty()).then(|| list.join(", "))
}

fn artwork(raw: &str) -> ResultOf<String> {
    if let Some(path) = raw.strip_prefix(ART).and_then(|p| p.strip_prefix('/')) {
        slug(path)?;
        return Ok(raw.into());
    }
    SITE.image(raw)
}

fn features(data: &Value, lang: &str, latest: bool) -> ResultOf<Vec<BookDetails>> {
    let language = match lang {
        "en" => "English",
        "es" => "Spanish",
        _ => return Err(DENIED.into()),
    };
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    let suggest = COVER_HOSTS.supported();
    for group in data["groupedFeatures"].as_array().ok_or(INVALID)? {
        for row in group["items"].as_array().ok_or(INVALID)? {
            if row["featureLanguage"] != language || (latest && row["updatedToday"] != true) {
                continue;
            }
            let id = slug(text(&row["slug"]).ok_or(INVALID)?)?;
            if !seen.insert(id) {
                continue;
            }
            let genres = row["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| text(&v["name"]).map(String::from))
                .collect();
            let cover_url = text(&row["badgeImage"]["url"]).and_then(|s| {
                if suggest {
                    artwork(s).ok()
                } else {
                    SITE.image(s).ok()
                }
            });
            books.push(BookDetails {
                key: format!("{lang}/{id}"),
                title: text(&row["name"]).ok_or(INVALID)?.into(),
                author: names(&row["creators"]),
                description: None,
                status: None,
                genres,
                cover_url,
            });
        }
    }
    Ok(books)
}

fn feature(key: &str) -> ResultOf<(BookDetails, HostHttpResponse)> {
    let (lang, _) = split(key)?;
    let (data, response) = catalogue()?;
    let item = features(&data, lang, false)?
        .into_iter()
        .find(|b| b.key == key)
        .ok_or(DENIED)?;
    Ok((item, response))
}

fn day(ms: i64) -> ResultOf<String> {
    let iso = time::wp_before(ms + 1000).ok_or(INVALID)?;
    Ok(iso[..10].into())
}

// America/New_York since 2007. Daylight time runs from the second Sunday
// of March at 07:00 UTC until the first Sunday of November at 06:00 UTC.
fn eastern_today(now: i64) -> ResultOf<i64> {
    let iso = day(now)?;
    let year = &iso[..4];
    if year < "2007" {
        return Err(INVALID.into());
    }
    let sunday = |month: &str, date: &str, hour: &str| -> ResultOf<i64> {
        let start =
            time::timestamp(&format!("{year}-{month}-{date}T{hour}:00:00Z")).ok_or(INVALID)?;
        Ok(start + (-(start.div_euclid(DAY) + 4)).rem_euclid(7) * DAY)
    };
    let dst = (sunday("03", "08", "07")?..sunday("11", "01", "06")?).contains(&now);
    Ok((now - (if dst { 4 } else { 5 }) * 3_600_000).div_euclid(DAY) * DAY)
}

fn index(key: &str) -> ResultOf<Vec<ChapterItem>> {
    let (lang, id) = split(key)?;
    let (_, response) = feature(key)?;
    let today = eastern_today(time::origin_date(&response)?)?;
    let start = today - 13 * DAY;
    let url = format!(
        "{}/api/service/v2/assets/feature-runs/{id}?dateAfter={}&dateBefore={}",
        SITE.base(),
        day(start)?,
        day(today)?
    );
    let data: Value = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
    let mut seen = BTreeSet::new();
    for row in data["dates"].as_array().ok_or(INVALID)? {
        let raw = row.as_str().ok_or(INVALID)?;
        let (date, _) = raw.split_once('T').ok_or(INVALID)?;
        let ms = time::timestamp(&format!("{date}T00:00:00Z")).ok_or(INVALID)?;
        if (start..=today).contains(&ms) && day(ms)? == date {
            seen.insert(ms);
        }
    }
    seen.into_iter()
        .map(|ms| {
            let date = day(ms)?;
            let title = if lang == "es" {
                format!("{}/{}/{}", &date[8..], &date[5..7], &date[..4])
            } else {
                date.clone()
            };
            Ok(ChapterItem {
                key: chapter_key(key, &date),
                title,
                number: Some((ms / DAY) as f32 / 100_000.0),
                date_upload: None,
            })
        })
        .collect()
}

fn strip(key: &str, part: &str) -> ResultOf<(ChapterItem, String)> {
    let (_, id) = split(key)?;
    let chapter = index(key)?
        .into_iter()
        .find(|c| c.key == part)
        .ok_or(DENIED)?;
    let date = part.rsplit('/').next().ok_or(DENIED)?.replace('-', "/");
    let doc = Node::parse(&get(&format!("{}/{id}/{date}", SITE.base()))?)?;
    if doc
        .select_first("[data-testid=paywall-contents]")?
        .is_some()
    {
        return Err("source.subscription".into());
    }
    let raw = doc
        .select_first("meta[property='og:image']")?
        .and_then(|n| n.attr("content"))
        .ok_or(INVALID)?;
    Ok((chapter, artwork(&raw)?))
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition()]
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        split(key).map_or("multi", |p| p.0)
    }
    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANGUAGE.selected(filters)?.unwrap_or("en");
        let start = page
            .checked_sub(1)
            .and_then(|i| i.checked_mul(40))
            .ok_or(INVALID)? as usize;
        let (data, _) = catalogue()?;
        let q = query.to_lowercase();
        let mut books = features(&data, lang, listing == "latest")?
            .into_iter()
            .filter(|b| {
                b.title.to_lowercase().contains(&q)
                    || b.author
                        .iter()
                        .chain(&b.genres)
                        .any(|s| s.to_lowercase().contains(&q))
            })
            .skip(start)
            .take(41)
            .map(|b| BookItem {
                key: b.key,
                title: b.title,
                author: b.author,
                cover_url: b.cover_url,
            })
            .collect::<Vec<_>>();
        let has_next_page = books.len() > 40;
        books.truncate(40);
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (_, id) = split(key)?;
        let (mut item, _) = feature(key)?;
        let doc = Node::parse(&get(&format!("{}/{id}", SITE.base()))?)?;
        for node in doc.select("script[type='application/ld+json']")? {
            let raw = node.outer_html();
            let Some(body) = raw
                .split_once('>')
                .and_then(|(_, s)| s.strip_suffix("</script>"))
            else {
                continue;
            };
            let Ok(series) = serde_json::from_str::<Value>(body) else {
                continue;
            };
            if series["@type"] != "ComicSeries" {
                continue;
            }
            item.description = text(&series["description"]).map(String::from);
            item.author = names(&series["author"]).or(item.author);
            break;
        }
        Ok(item)
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        index(key)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, url) = strip(key, part)?;
        Ok(vec![SITE.image(&url)?])
    }
}

pub(super) fn selected(req: &Request, key: &str) -> Result<Page, Failure> {
    let (chapter, image) = strip(&req.work_key, key).map_err(|error| match error.as_str() {
        DENIED => Failure::Permission,
        INVALID | LIMIT => Failure::InvalidResponse,
        "source.subscription" => Failure::Subscription,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.removed" => Failure::Removed,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    })?;
    let lang = split(&req.work_key).map_err(|_| Failure::Permission)?.0;
    let edition = Edition {
        direction: Some(SITE.direction),
        language: Some(lang),
        ..Edition::manga()
    };
    let review = SITE.image(&image).is_err();
    let mut part = edition.part(key, &chapter.title, edition.numbered_images(0, [image])?);
    part.number = chapter.number.map(|n| n.to_string());
    let page = edition.work(&req.work_key, SITE.name, vec![part]).into();
    if review {
        review_origin(req, page, ART)
    } else {
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_york_midnights() -> ResultOf<()> {
        for (stamp, expected) in [
            ("2026-01-01T04:59:59Z", "2025-12-31"),
            ("2026-01-01T05:00:00Z", "2026-01-01"),
            ("2026-03-08T04:30:00Z", "2026-03-07"),
            ("2026-03-09T04:30:00Z", "2026-03-09"),
            ("2026-11-01T04:30:00Z", "2026-11-01"),
            ("2026-11-02T04:30:00Z", "2026-11-01"),
        ] {
            assert_eq!(
                day(eastern_today(time::timestamp(stamp).ok_or(INVALID)?)?)?,
                expected
            );
        }
        Ok(())
    }
    #[test]
    fn cdn_never_receives_catalog_access() {
        assert!(!SITE.origins.contains(&ART));
        assert!(artwork("https://assets.amuniversal.com.invalid/a").is_err());
        assert!(artwork("https://assets.amuniversal.com/a?query").is_err());
    }
}
