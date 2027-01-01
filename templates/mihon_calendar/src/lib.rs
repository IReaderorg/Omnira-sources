//! Keiyoushi src/all/commitstrip and src/en/reallifecomics,
//! 79b9d048914d, Apache-2.0. Calendar indexes, never entitlement clocks.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::{html::Node, http},
    templates::catalog::Select,
};
use std::{collections::HashSet, marker::PhantomData};

pub trait Config: Default {
    fn site() -> &'static Site;
    const COMMIT_STRIP: bool;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[("English", "en"), ("Français", "fr")],
};

// ABI 1 guests have no system clock. Use only the public site's calendar year,
// bounded and used solely for the list of archive headings.
fn calendar_year(url: &str) -> ResultOf<u32> {
    let mut request = HostHttpRequest::get(url);
    request.use_cookies = false;
    request.allow_redirects = false;
    let response = http::request(&request)?;
    if response.final_url != url || response.status != 200 {
        return Err(DENIED.into());
    }
    response
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("date"))
        .and_then(|(_, s)| s.split_whitespace().nth(3))
        .and_then(|s| s.parse().ok())
        .filter(|y| (1999..=2100).contains(y))
        .ok_or_else(|| INVALID.into())
}

impl<C: Config> Family<C> {
    fn first(&self) -> u32 {
        if C::COMMIT_STRIP { 2012 } else { 1999 }
    }

    fn item(&self, lang: &str, year: u32) -> ResultOf<BookItem> {
        let site = C::site();
        let (author, cover) = match (C::COMMIT_STRIP, lang) {
            (true, "en") => ("Mark Nightingale", "https://i.imgur.com/HODJlt9.jpg"),
            (true, "fr") => ("Thomas Gx", "https://i.imgur.com/I7ps9zS.jpg"),
            (false, "en") if !(2016..=2017).contains(&year) => ("Maelyn Dean", "/images/logo.png"),
            _ => return Err(DENIED.into()),
        };
        if !(self.first()..=2100).contains(&year) {
            return Err(DENIED.into());
        }
        Ok(BookItem {
            key: format!("{lang}/{year}"),
            title: format!("{} ({year})", site.name),
            author: Some(author.into()),
            cover_url: Some(site.image(cover)?),
        })
    }

    fn parse(&self, key: &str) -> ResultOf<BookItem> {
        let (lang, year) = key.split_once('/').ok_or(DENIED)?;
        let item = self.item(lang, year.parse::<u32>().map_err(|_| DENIED)?)?;
        if item.key != key {
            return Err(DENIED.into());
        }
        Ok(item)
    }

    fn index(&self, key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
        self.parse(key)?;
        let base = C::site().base();
        let mut seen = HashSet::new();
        let mut items = vec![];
        if C::COMMIT_STRIP {
            let prefix = format!("{base}/{key}");
            let first = match get(&format!("{prefix}/?")) {
                Ok(body) => body,
                Err(e) if e == "source.removed" => return Ok(items),
                Err(e) => return Err(e),
            };
            let doc = Node::parse(&first)?;
            let pages = doc
                .select_first(".wp-pagenavi .pages")?
                .map(|n| n.text())
                .unwrap_or_else(|| "1".into());
            let count = pages
                .rsplit(|c: char| !c.is_ascii_digit())
                .find(|v| !v.is_empty())
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(INVALID)?;
            if count > 12 {
                return Err(LIMIT.into());
            }
            let (lang, year) = key.split_once('/').ok_or(INVALID)?;
            for i in 1..=count {
                let next;
                let list = if i == 1 {
                    // WordPress redirects /page/1/. The archive response
                    // already contains the first page in this edition.
                    &doc
                } else {
                    next = Node::parse(&get(&format!("{prefix}/page/{i}/"))?)?;
                    &next
                };
                for a in list.select(".excerpt a")? {
                    let raw = a.attr("href").ok_or(INVALID)?;
                    let path = links::path(C::site(), "", &raw)?;
                    let path = path.strip_prefix(&format!("{lang}/")).unwrap_or(&path);
                    if !path.starts_with(&format!("{year}/")) {
                        return Err(DENIED.into());
                    }
                    if !seen.insert(path.to_owned()) {
                        continue;
                    }
                    let title = a
                        .select_first("span")?
                        .ok_or(INVALID)?
                        .text()
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    items.push((
                        ChapterItem {
                            key: chapter_key(key, path.trim_end_matches('/')),
                            title,
                            number: None,
                            date_upload: None,
                        },
                        format!("{lang}/{path}"),
                    ));
                }
            }
            items.reverse();
        } else {
            let year = key.split_once('/').ok_or(INVALID)?.1;
            let route = format!("archivepage.php?year={year}");
            let doc = Node::parse(&get(&format!("{base}/{route}"))?)?;
            let mut month = String::new();
            for n in doc.select("h4.month, .calendar tbody tr td a")? {
                let Some(href) = n.attr("href") else {
                    month = n.text();
                    continue;
                };
                let url = links::absolute(C::site(), &route, &href)?;
                let path = url
                    .strip_prefix(base)
                    .and_then(|s| s.strip_prefix('/'))
                    .ok_or(DENIED)?;
                if !seen.insert(path.to_owned()) {
                    continue;
                }
                let id = path.replace('?', "~").replace('=', "_");
                items.push((
                    ChapterItem {
                        key: chapter_key(key, &id),
                        title: format!("{month} {}", n.text()).trim().to_string(),
                        number: None,
                        date_upload: None,
                    },
                    path.into(),
                ));
            }
        }
        for (i, (c, _)) in items.iter_mut().enumerate() {
            c.number = Some((i + usize::from(C::COMMIT_STRIP)) as f32);
        }
        Ok(items)
    }
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("en")
    }
    fn filters(&self) -> Vec<FilterDef> {
        if C::COMMIT_STRIP {
            vec![LANG.definition()]
        } else {
            vec![]
        }
    }
    fn browse(
        &self,
        _: &str,
        query: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let lang = if C::COMMIT_STRIP {
                LANG.selected(fields)?.unwrap_or("en")
            } else {
                "en"
            };
            let base = self.site().base();
            let url = if C::COMMIT_STRIP {
                format!("{base}/{lang}/2012/?")
            } else {
                format!("{base}/archivepage.php?year=1999")
            };
            for year in (self.first()..=calendar_year(&url)?).rev() {
                if !C::COMMIT_STRIP && (2016..=2017).contains(&year) {
                    continue;
                }
                let book = self.item(lang, year)?;
                if book.title.to_lowercase().contains(&query.to_lowercase()) {
                    books.push(book);
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let item = self.parse(key)?;
        let description = match (C::COMMIT_STRIP, self.language(key)) {
            (true, "fr") => "Le blog qui raconte la vie des codeurs",
            (true, _) => "The blog relating the daily life of web agency developers.",
            _ => "The normal daily lives of some abnormal people.",
        };
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            description: Some(description.into()),
            genres: vec![],
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(self.index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, path) = self
            .index(key)?
            .into_iter()
            .find(|(c, _)| c.key == part)
            .ok_or(DENIED)?;
        let doc = Node::parse(&get(&format!("{}/{path}", self.site().base()))?)?;
        let selector = if C::COMMIT_STRIP {
            ".entry-content p img"
        } else {
            ".comic img"
        };
        let source = doc
            .select_first(selector)?
            .and_then(|n| n.attr("src"))
            .ok_or(INVALID)?;
        Ok(vec![links::absolute(self.site(), &path, &source)?])
    }
}
