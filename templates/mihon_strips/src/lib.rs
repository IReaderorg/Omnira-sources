//! Archive readers adapted from Keiyoushi src/en/{schlockmercenary,irovedout,
//! killsixbilliondemons} at 79b9d048914d, Apache License 2.0. See guest notices.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use std::{collections::BTreeSet, marker::PhantomData};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Schlock,
    Roved,
    Demons,
}
use Mode::*;
pub trait Config: Default {
    const MODE: Mode;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Archive<C: Config>(PhantomData<C>);
struct Chapter {
    info: ChapterItem,
    docs: Vec<String>,
}
fn html(site: &Site, path: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{path}", site.base()))?)
}
fn path(site: &Site, p: &str, link: &Node) -> ResultOf<String> {
    links::path(site, p, &link.attr("href").ok_or(INVALID)?)
}
fn book(
    key: String,
    title: String,
    writer: &str,
    cover_url: Option<String>,
    description: Option<String>,
    completed: bool,
) -> BookDetails {
    BookDetails {
        key,
        title,
        author: Some(writer.into()),
        cover_url,
        description,
        genres: vec![],
        status: completed.then(|| "Completed".into()),
    }
}
fn options(site: &Site, d: &Node) -> ResultOf<Vec<(String, String, bool)>> {
    let mut out = vec![];
    for opt in d.select("#chapter option")? {
        let text = opt.text();
        let value = opt.attr("value").unwrap_or_default();
        if value.is_empty() || value == "0" || text.trim().eq_ignore_ascii_case("select chapter") {
            continue;
        }
        let label = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = label.split(" (").next().ok_or(INVALID)?.trim();
        out.push((
            links::path(site, "", &value)?,
            name.to_string(),
            name.parse::<f32>().is_err(),
        ));
    }
    Ok(out)
}
fn books<C: Config>(group: bool, want: Option<&str>) -> ResultOf<Vec<BookDetails>> {
    let site = C::site();
    let mut out = vec![];
    match C::MODE {
        Roved => {
            if !site.nsfw {
                return Err(DENIED.into());
            }
            let mut b = book(
                "archive".into(),
                "I Roved Out in Search of Truth and Love".into(),
                "Alexis Flower",
                Some(site.image("https://i.ibb.co/2g7Htwq/irovedout.png")?),
                Some("A fantasy webcomic written and illustrated by Alexis Flower.".into()),
                false,
            );
            b.status = Some("Ongoing".into());
            b.genres.push("Fantasy".into());
            out.push(b);
        }
        Schlock => {
            for node in html(site, "archives/")?.select("div.archive-book")? {
                let a = node.select_first("h4 > a")?.ok_or(INVALID)?;
                let p = path(site, "archives/", &a)?;
                let raw = node
                    .select_first("img")?
                    .and_then(|v| v.attr("src"))
                    .unwrap_or_else(|| "/static/img/logo.b6dacbb8.jpg".into());
                let cover =
                    links::absolute(site, "archives/", raw.split('?').next().ok_or(INVALID)?).ok();
                out.push(book(
                    p,
                    a.text(),
                    "Howard Tayler",
                    cover,
                    node.select_first("p")?.map(|v| v.text()),
                    true,
                ));
            }
        }
        Demons => {
            let d = html(site, "")?;
            let latest = d
                .select_first(".post-title")?
                .map(|v| v.text().to_lowercase())
                .unwrap_or_default();
            for (p, name, _) in options(site, &d)?.into_iter().filter(|v| v.2) {
                let mode = if group { "grouped" } else { "pages" };
                let key = format!("{mode}/{p}");
                let partial = name
                    .split_once(": ")
                    .map(|v| v.1)
                    .unwrap_or(&name)
                    .to_lowercase();
                let mut cover = None;
                if want.is_none() || want == Some(&key) {
                    if want.is_none() && out.len() >= 12 {
                        return Err(LIMIT.into());
                    }
                    match html(site, &format!("{p}?order=ASC")) {
                        Ok(archive) => {
                            cover = archive
                                .select_first(".comic-thumbnail-in-archive a img")?
                                .and_then(|v| links::absolute(site, &p, &v.attr("src")?).ok());
                        }
                        // A transport failure for optional artwork does not
                        // invalidate the book already found in the index.
                        Err(error)
                            if matches!(
                                error.as_str(),
                                "source.network" | "source.unavailable" | "source.timeout"
                            ) => {}
                        Err(error) => return Err(error),
                    }
                }
                out.push(book(
                    key,
                    name,
                    "Abbadon",
                    cover,
                    Some("A graphic novel serialized as a webcomic by Abbadon.".into()),
                    !latest.contains(&partial),
                ));
            }
        }
    }
    Ok(out)
}
fn links_in_archive(site: &Site, p: &str, budget: &mut usize) -> ResultOf<Vec<(String, String)>> {
    let mut current = format!("{p}?order=ASC");
    let mut seen = BTreeSet::new();
    let mut posts = vec![];
    loop {
        *budget = budget.checked_sub(1).ok_or(LIMIT)?;
        if !seen.insert(current.clone()) {
            return Err(INVALID.into());
        }
        let d = html(site, &current)?;
        for a in d.select(".comic-thumbnail-in-archive a")? {
            posts.push((
                path(site, &current, &a)?,
                a.attr("title").unwrap_or_default(),
            ));
        }
        let Some(next) = d
            .select_first(".paginav-next a")?
            .and_then(|n| n.attr("href"))
            .filter(|s| !s.is_empty())
        else {
            break;
        };
        let url = links::absolute(site, &current, &next)?;
        let next = url
            .strip_prefix(site.base())
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(DENIED)?;
        if !next.starts_with(p) {
            return Err(DENIED.into());
        }
        current = next.into();
    }
    Ok(posts)
}
fn demons(site: &Site, key: &str) -> ResultOf<Vec<Chapter>> {
    let (mode, work) = key.split_once('/').ok_or(DENIED)?;
    if !matches!(mode, "grouped" | "pages") {
        return Err(DENIED.into());
    }
    let rows = options(site, &html(site, "")?)?;
    let start = rows.iter().position(|r| r.2 && r.0 == work).ok_or(DENIED)?;
    let active = rows.iter().rposition(|v| !v.2);
    let mut chapters = vec![];
    let mut budget = 18usize;
    for (i, (p, title, _)) in rows
        .iter()
        .enumerate()
        .skip(start + 1)
        .take_while(|(_, v)| !v.2)
    {
        let label = format!("Chapter {title}");
        let number = (i - start) as f32;
        let docs = links_in_archive(site, p, &mut budget)?;
        if mode == "grouped" && active != Some(i) {
            chapters.push(Chapter {
                info: ChapterItem {
                    key: chapter_key(key.trim_end_matches('/'), p),
                    title: label,
                    number: Some(number),
                    date_upload: None,
                },
                docs: docs.into_iter().map(|v| v.0).collect(),
            });
        } else {
            for (j, (path, desc)) in docs.into_iter().enumerate() {
                let n = j + 1;
                let title = if desc.is_empty() {
                    format!("{label} Page {n}")
                } else {
                    format!("{label} - {desc}")
                };
                let info = ChapterItem {
                    key: chapter_key(key.trim_end_matches('/'), &path),
                    title,
                    number: Some(number + n as f32 / 1000.),
                    date_upload: None,
                };
                chapters.push(Chapter {
                    info,
                    docs: vec![format!("{path}?order=ASC")],
                });
            }
        }
    }
    Ok(chapters)
}
fn roved(site: &Site, key: &str) -> ResultOf<Vec<Chapter>> {
    if key != "archive" || !site.nsfw {
        return Err(DENIED.into());
    }
    let mut out = vec![];
    let mut books = 0;
    for a in html(site, "")?.select("#menu-menu > li > a[href]")? {
        let Some(href) = a
            .attr("href")
            .filter(|s| s.starts_with(&format!("{}/archive", site.base())))
        else {
            continue;
        };
        let p = links::path(site, "", &href)?;
        books += 1;
        if books > 10 {
            return Err(LIMIT.into());
        }
        for wrap in html(site, &p)?.select(".comic-archive-chapter-wrap")? {
            let name = wrap
                .select_first(".comic-archive-chapter")?
                .ok_or(INVALID)?
                .text();
            let docs = wrap
                .select(".comic-archive-list-wrap .comic-archive-title > a")?
                .iter()
                .map(|a| path(site, &p, a))
                .collect::<ResultOf<Vec<_>>>()?;
            let Some(first) = docs.first() else {
                continue;
            };
            let date_upload = wrap.select(".comic-archive-date")?.last().and_then(|v| {
                let s = v.text();
                let mut fields = s.split_whitespace();
                let (m, d, y) = (
                    fields.next()?,
                    fields.next()?.trim_end_matches(','),
                    fields.next()?,
                );
                time::timestamp(&format!("Day, {d} {m} {y} 00:00:00 GMT"))
            });
            let info = ChapterItem {
                key: chapter_key(key, first),
                title: format!("Book {books}: {name}"),
                number: Some((out.len() + 1) as f32),
                date_upload,
            };
            out.push(Chapter { info, docs });
        }
    }
    Ok(out)
}
fn next_day(day: &str) -> ResultOf<String> {
    let mut fields = day.split('-');
    let mut number = || {
        fields
            .next()
            .ok_or(INVALID)?
            .parse::<u32>()
            .map_err(|_| INVALID)
    };
    let (y, m, d) = (number()?, number()?, number()?);
    let next = format!("{y:04}-{m:02}-{:02}", d + 1);
    if stamp(&next).is_some() {
        return Ok(next);
    }
    Ok(if m == 12 {
        format!("{:04}-01-01", y + 1)
    } else {
        format!("{y:04}-{:02}-01", m + 1)
    })
}
fn stamp(day: &str) -> Option<i64> {
    time::timestamp(&format!("{day}T00:00:00Z"))
}
fn schlock(site: &Site, key: &str) -> ResultOf<Vec<Chapter>> {
    let mut all = vec![];
    for node in html(site, "archives/")?.select("div.archive-book")? {
        let book = path(
            site,
            "archives/",
            &node.select_first("h4 > a")?.ok_or(INVALID)?,
        )?;
        for a in node.select("ul.chapters > li > a")? {
            let url = a.attr("href").ok_or(INVALID)?;
            let date = url.get(url.len().saturating_sub(10)..).ok_or(INVALID)?;
            let ms = stamp(date).ok_or(INVALID)?;
            all.push((book.clone(), date.to_string(), ms, a.text()));
        }
    }
    let mut out = vec![];
    for (i, (book, day, ms, title)) in all.iter().enumerate() {
        if book != key {
            continue;
        }
        let span = all.get(i + 1).map(|v| (v.2 - ms) / 86_400_000).unwrap_or(1);
        if !(1..=512).contains(&span) {
            return Err(LIMIT.into());
        }
        let mut docs = vec![day.clone()];
        for _ in 1..span {
            docs.push(next_day(docs.last().ok_or(INVALID)?)?);
        }
        let info = ChapterItem {
            key: chapter_key(key, day),
            title: title.clone(),
            date_upload: Some(*ms),
            number: Some((out.len() + 1) as f32),
        };
        out.push(Chapter { info, docs });
    }
    Ok(out)
}
fn schlock_page_range(total: usize, cursor: Option<&str>) -> ResultOf<(usize, usize, Option<String>)> {
    if total > 512 {
        return Err(LIMIT.into());
    }
    let start = match cursor {
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|n| *n > 0 && *n % 32 == 0)
            .ok_or(INVALID)?,
        None => 0,
    };
    if start >= total {
        return Err(DENIED.into());
    }
    let end = start.saturating_add(32).min(total);
    let next = (end < total).then(|| end.to_string());
    Ok((start, end, next))
}
fn index<C: Config>(key: &str) -> ResultOf<Vec<Chapter>> {
    match C::MODE {
        Demons => demons(C::site(), key),
        Roved => roved(C::site(), key),
        Schlock => schlock(C::site(), key),
    }
}
fn original(raw: &str) -> String {
    let (base, query) = raw
        .split_once('?')
        .map(|(v, _)| (v, &raw[v.len()..]))
        .unwrap_or((raw, ""));
    if let Some((stem, ext)) = base.rsplit_once('.')
        && let Some((file, size)) = stem.rsplit_once('-')
        && matches!(
            ext.to_ascii_lowercase().as_str(),
            "jpeg" | "jpg" | "png" | "webp" | "gif"
        )
        && let Some((width, height)) = size.split_once('x')
        && width.parse::<u32>().is_ok()
        && height.parse::<u32>().is_ok()
    {
        return format!("{file}.{ext}{query}");
    }
    raw.into()
}
impl<C: Config> Reader for Archive<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        if C::MODE == Demons {
            vec![FilterDef::Toggle {
                id: "grouped".into(),
                label: "Group ended chapters".into(),
                default: false,
            }]
        } else {
            vec![]
        }
    }
    fn browse(&self, _: &str, q: &str, p: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if p != 1 {
            return Err(UNSUPPORTED.into());
        }
        let group = f.iter().any(|v| v.id == "grouped" && v.value == "true");
        let needle = q.to_lowercase();
        let books = books::<C>(group, None)?
            .into_iter()
            .filter(|b| b.title.to_lowercase().contains(&needle))
            .map(|v| BookItem {
                key: v.key,
                title: v.title,
                author: v.author,
                cover_url: v.cover_url,
            })
            .collect();
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        books::<C>(key.starts_with("grouped/"), Some(key))?
            .into_iter()
            .find(|v| v.key == key)
            .ok_or_else(|| DENIED.into())
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index::<C>(key)?.into_iter().map(|v| v.info).collect())
    }
    fn chapter_work<'a>(&self, key: &'a str) -> Option<&'a str> {
        if C::MODE == Demons
            && let Some((mode, path)) = key.split_once('/')
            && matches!(mode, "pages" | "grouped")
            && let Some(path) = path.strip_prefix("chapter/")
            && let Some((book, suffix)) = path.split_once('/')
            && !book.is_empty()
            && (suffix.starts_with("chapter/") || suffix.starts_with("/chapter/"))
        {
            // The archive route itself begins with chapter/ and ends in a slash.
            return key.get(..key.len() - suffix.len());
        }
        key.split_once("/chapter/").map(|(work, _)| work)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let alias = (C::MODE == Demons && key.ends_with('/'))
            .then(|| part.strip_prefix(key)?.strip_prefix("/chapter/"))
            .flatten()
            .map(|id| chapter_key(key.trim_end_matches('/'), id));
        let part = alias.as_deref().unwrap_or(part);
        let ch = index::<C>(key)?
            .into_iter()
            .find(|v| v.info.key == part)
            .ok_or(DENIED)?;
        if ch.docs.len() > 32 {
            return Err(LIMIT.into());
        }
        let mut pages = vec![];
        for p in ch.docs {
            let sel = if C::MODE == Schlock {
                format!("div#strip-{p} > img")
            } else {
                "#comic img[src]".into()
            };
            let imgs = html(self.site(), &p)?.select(&sel)?;
            if imgs.is_empty() {
                return Err(INVALID.into());
            }
            for img in imgs {
                let raw = img.attr("src").ok_or(INVALID)?;
                let raw = if C::MODE == Demons {
                    original(&raw)
                } else {
                    raw
                };
                pages.push(links::absolute(self.site(), &p, &raw)?);
            }
        }
        Ok(pages)
    }
    fn illustrated_batch(
        &self,
        key: &str,
        chapter: &ChapterItem,
        next_chapter: Option<&ChapterItem>,
        cursor: Option<&str>,
    ) -> ResultOf<(usize, Vec<(String, Option<String>)>, Option<String>)> {
        if C::MODE != Schlock {
            if cursor.is_some() {
                return Err(UNSUPPORTED.into());
            }
            return Ok((0, self.illustrated_pages(key, &chapter.key)?, None));
        }
        let day = chapter
            .key
            .rsplit_once("/chapter/")
            .map(|(_, day)| day)
            .ok_or(DENIED)?;
        let start_ms = stamp(day).ok_or(INVALID)?;
        let total = if let Some(next_chapter) = next_chapter {
            let next_day = next_chapter
                .key
                .rsplit_once("/chapter/")
                .map(|(_, day)| day)
                .ok_or(INVALID)?;
            let next_ms = stamp(next_day).ok_or(INVALID)?;
            let span = (next_ms - start_ms) / 86_400_000;
            usize::try_from(span).ok().filter(|n| (1..=512).contains(n)).ok_or(LIMIT)?
        } else {
            1
        };
        if chapter.key != chapter_key(key, day) {
            return Err(DENIED.into());
        }
        let (start, end, next) = schlock_page_range(total, cursor)?;
        let mut pages = Vec::with_capacity(end - start);
        let mut page_day = day.to_string();
        for _ in 0..start {
            page_day = next_day(&page_day)?;
        }
        for _ in start..end {
            let doc = html(self.site(), &page_day)?;
            let image = doc
                .select_first(&format!("div#strip-{page_day} > img"))?
                .ok_or(INVALID)?;
            let raw = image.attr("src").ok_or(INVALID)?;
            pages.push((links::absolute(self.site(), &page_day, &raw)?, None));
            page_day = next_day(&page_day)?;
        }
        Ok((start, pages, next))
    }
}

#[cfg(test)]
mod tests {
    use super::schlock_page_range;

    #[test]
    fn schlock_page_continuation_is_contiguous_at_32() {
        let (start, end, next) = schlock_page_range(42, None).expect("first batch");
        assert_eq!((start, end, next.as_deref()), (0, 32, Some("32")));
        let (start, end, next) = schlock_page_range(42, Some("32")).expect("continued batch");
        assert_eq!((start, end, next.as_deref()), (32, 42, None));
    }

    #[test]
    fn schlock_page_continuation_rejects_unaligned_or_exhausted_cursors() {
        assert!(schlock_page_range(42, Some("31")).is_err());
        assert!(schlock_page_range(42, Some("64")).is_err());
    }
}
