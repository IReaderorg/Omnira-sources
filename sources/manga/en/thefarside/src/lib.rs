//! The Far Side. See NOTICE for the Kotlin source and license.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

static SITE: Site = Site {
    id: "org.omnira.en.thefarside",
    name: "The Far Side",
    lang: "en",
    origins: &["https://www.thefarside.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Gary Larson’s daily cartoons, collections, sketchbooks and New Stuff.",
};
const SECTIONS: [(&str, &str); 4] = [
    ("daily", "The Daily Dose"),
    ("new-stuff", "New Stuff"),
    ("comic-collections", "Comic Collections"),
    ("sketchbooks", "Sketchbooks"),
];
#[derive(Default)]
struct Provider;
fn section(key: &str) -> ResultOf<(&'static str, Node)> {
    let (_, title) = SECTIONS.iter().find(|v| v.0 == key).ok_or(DENIED)?;
    let path = if key == "daily" { "" } else { key };
    Ok((*title, document(path)?))
}
fn document(path: &str) -> ResultOf<Node> {
    if !path.is_empty() {
        safe_path(path)?;
    }
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}
fn date(s: &str) -> Option<(String, i64)> {
    let mut fields = s.split_whitespace();
    let first = fields.next()?;
    let month = if first.ends_with(',') {
        fields.next()?
    } else {
        first
    };
    let month = 1 + [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ]
    .iter()
    .position(|&m| m == month)?;
    let day = fields.next()?.trim_end_matches(',').parse::<u8>().ok()?;
    let year = fields.next()?.parse::<u16>().ok()?;
    let iso = format!("{year:04}-{month:02}-{day:02}");
    let midnight = time::timestamp(&format!("{iso}T00:00:00Z"))?;
    // Central time midnight in the modern Daily Dose archive.
    let weekday = (midnight / 86_400_000 + 4).rem_euclid(7);
    let last_sunday = day as i64 - weekday;
    let daylight = match month {
        4..=10 => true,
        3 => last_sunday >= 8 && (weekday != 0 || last_sunday >= 15),
        11 => last_sunday <= 0 || (weekday == 0 && day <= 7),
        _ => false,
    };
    Some((
        iso.replace('-', "/"),
        midnight + if daylight { 5 } else { 6 } * 3_600_000,
    ))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if page != 1 {
            return Err(UNSUPPORTED.into());
        }
        let books = SECTIONS
            .into_iter()
            .filter(|(_, title)| title.to_lowercase().contains(&q.to_lowercase()))
            .map(|(key, title)| BookItem {
                key: key.into(),
                title: title.into(),
                author: Some("Gary Larson".into()),
                cover_url: None,
            })
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (title, doc) = section(key)?;
        let cover = doc
            .select_first("main img[data-src]")?
            .and_then(|v| v.attr("data-src"))
            .or(doc
                .select_first("meta[property='og:image']")?
                .and_then(|v| v.attr("content")));
        Ok(BookDetails {
            key: key.into(),
            title: title.into(),
            author: Some("Gary Larson".into()),
            status: None,
            genres: vec![],
            description: doc.select_first("main p.lead")?.map(|p| p.text()),
            cover_url: cover.and_then(|v| links::absolute(&SITE, key, &v).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (_, mut doc) = section(key)?;
        let mut chapters = vec![];
        match key {
            "daily" => {
                let mut last = i64::MAX;
                loop {
                    let title = doc
                        .select_first(".tfs-section-header h3")?
                        .ok_or(INVALID)?
                        .text();
                    let (path, ms) = date(&title).ok_or(INVALID)?;
                    if ms >= last {
                        return Err(INVALID.into());
                    }
                    last = ms;
                    chapters.push(ChapterItem {
                        key: chapter_key(key, &path),
                        title,
                        date_upload: Some(ms),
                        number: Some((ms / 86_400_000) as f32 / 100_000.0),
                    });
                    let Some(prev) = doc
                        .select("a.tfs-button")?
                        .into_iter()
                        .find(|n| n.text().contains("Previous Day"))
                    else {
                        break;
                    };
                    let next = links::path(&SITE, &path, &prev.attr("href").ok_or(INVALID)?)?;
                    if next.len() != 10 || !next.bytes().all(|b| b.is_ascii_digit() || b == b'/') {
                        return Err(DENIED.into());
                    }
                    if chapters.len() >= 8 {
                        return Err(LIMIT.into());
                    }
                    doc = document(&next)?;
                }
                chapters.reverse();
            }
            "new-stuff" => {
                let door = doc
                    .select_first("a.tfs-new-stuff-letter__door")?
                    .and_then(|a| a.attr("href"))
                    .ok_or(INVALID)?;
                let lab = links::path(&SITE, key, &door)?;
                for slide in document(&lab)?.select(".swiper-slide[data-path]")? {
                    let path = links::path(&SITE, &lab, &slide.attr("data-path").ok_or(INVALID)?)?;
                    let slug = path
                        .strip_prefix("new-stuff/")
                        .ok_or(DENIED)?
                        .rsplit('/')
                        .next()
                        .ok_or(INVALID)?;
                    let title = slug
                        .split('-')
                        .map(|word| {
                            let mut chars = word.chars();
                            chars
                                .next()
                                .map(|c| format!("{}{}", c.to_uppercase(), chars.as_str()))
                                .unwrap_or_default()
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let date_upload = slide
                        .select_first(".tfs-comic-new__meta > span")?
                        .and_then(|v| date(&v.text()))
                        .map(|t| t.1);
                    chapters.push(ChapterItem {
                        key: chapter_key(key, &path),
                        title,
                        date_upload,
                        number: None,
                    });
                }
                chapters.reverse();
            }
            _ => {
                for a in doc.select("a.tfs-page-preview__header[href]")? {
                    let path = links::path(&SITE, key, &a.attr("href").ok_or(INVALID)?)?;
                    let Some(id) = path.strip_prefix(&format!("{key}/")) else {
                        continue;
                    };
                    let n = id
                        .split('/')
                        .next()
                        .ok_or(INVALID)?
                        .parse::<u32>()
                        .map_err(|_| INVALID)?;
                    chapters.push(ChapterItem {
                        key: chapter_key(key, &path),
                        title: a.text(),
                        date_upload: None,
                        number: Some(n as f32),
                    });
                }
                chapters.sort_by_key(|v| v.number.unwrap_or_default() as u32);
            }
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        Ok(self
            .illustrated_pages(key, part)?
            .into_iter()
            .map(|v| v.0)
            .collect())
    }
    fn illustrated_pages(&self, key: &str, part: &str) -> ResultOf<Vec<(String, Option<String>)>> {
        if !self.chapters(key)?.iter().any(|ch| ch.key == part) {
            return Err(DENIED.into());
        }
        let path = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let doc = document(path)?;
        let nodes = if key == "new-stuff" {
            let target = format!("/{path}");
            doc.select(".swiper-slide[data-path]")?
                .into_iter()
                .filter(|v| v.attr("data-path").as_ref() == Some(&target))
                .collect()
        } else {
            doc.select(".js-comic, .tfs-post__sketch-image")?
        };
        nodes
            .into_iter()
            .map(|node| {
                let raw = node
                    .select_first("img[data-src]")?
                    .and_then(|v| v.attr("data-src"))
                    .ok_or(INVALID)?;
                let alt = node
                    .select_first("figcaption")?
                    .map(|v| v.text())
                    .filter(|v| !v.is_empty());
                Ok((links::absolute(&SITE, path, &raw)?, alt))
            })
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
