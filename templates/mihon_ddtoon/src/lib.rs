//! Keiyoushi lib-multisrc/ddtoon, src/ko/ddtoon and src/ko/comictt.
//! 79b9d048914d, Apache-2.0. Primary registered fronts only.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
    const COMICTT: bool;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

fn fields(comictt: bool) -> Vec<Select<'static>> {
    let mut list = vec![
        Select {
            label: "정렬",
            id: "odtype",
            options: if comictt {
                &[("최신순", ""), ("인기순", "hits"), ("신작순", "ctime")]
            } else {
                &[("최신순", ""), ("인기순", "hits")]
            },
        },
        Select {
            label: "상태",
            id: "sl",
            options: &[("연재", ""), ("완결", "2")],
        },
        Select {
            label: "장르",
            id: "type1",
            options: &[
                ("전체", ""),
                ("성인", "6"),
                ("드라마", "7"),
                ("판타지", "8"),
                ("액션", "9"),
                ("로맨스", "10"),
                ("일상", "11"),
                ("개그", "12"),
                ("미스터리", "13"),
                ("순정", "14"),
                ("스포츠", "15"),
                ("BL", "16"),
                ("스릴러", "17"),
                ("무협", "18"),
                ("학원", "19"),
                ("공포", "20"),
                ("스토리", "21"),
            ],
        },
        Select {
            label: "요일",
            id: "type2",
            options: if comictt {
                &[
                    ("전체", ""),
                    ("월", "54"),
                    ("화", "55"),
                    ("수", "56"),
                    ("목", "57"),
                    ("금", "58"),
                    ("토일", "5960"),
                ]
            } else {
                &[
                    ("전체", ""),
                    ("월", "54"),
                    ("화", "55"),
                    ("수", "56"),
                    ("목", "57"),
                    ("금", "58"),
                    ("토", "59"),
                    ("일", "60"),
                    ("10일", "61"),
                ]
            },
        },
    ];
    if !comictt {
        list.push(Select {
            label: "초성",
            id: "type3",
            options: &[
                ("전체", ""),
                ("ㄱ", "1"),
                ("ㄴ", "2"),
                ("ㄷ", "3"),
                ("ㄹ", "4"),
                ("ㅁ", "5"),
                ("ㅂ", "6"),
                ("ㅅ", "7"),
                ("ㅇ", "8"),
                ("ㅈ", "9"),
                ("ㅊ", "10"),
                ("ㅋ", "11"),
                ("ㅌ", "12"),
                ("ㅍ", "13"),
                ("ㅎ", "14"),
                ("A-Z", "15"),
                ("0-9", "16"),
            ],
        });
    }
    list
}

fn id(raw: &str) -> ResultOf<&str> {
    if raw.is_empty() || raw.len() > 18 || !raw.bytes().all(|c| c.is_ascii_digit()) {
        return Err(DENIED.into());
    }
    Ok(raw)
}

fn viewer_link<'a>(site: &Site, url: &'a str) -> ResultOf<(&'a str, &'a str)> {
    let url = url.split('#').next().ok_or(DENIED)?;
    let (path, query) = url.split_once('?').ok_or(DENIED)?;
    let route = if let Some(rest) = path.strip_prefix(site.base()) {
        rest.strip_prefix('/').ok_or(DENIED)?
    } else {
        path
    };
    let route = route
        .strip_prefix('/')
        .or_else(|| route.strip_prefix("./"))
        .unwrap_or(route);
    if !matches!(route, "mview1.php" | "mview2.php") {
        return Err(DENIED.into());
    }
    let mut ids = query.split('&').filter_map(|pair| pair.strip_prefix("id="));
    let key = id(ids.next().ok_or(DENIED)?)?;
    if ids.next().is_some() {
        return Err(DENIED.into());
    }
    Ok((route, key))
}

fn href(site: &Site, node: &Node, expected: &str) -> ResultOf<String> {
    let url = node.attr("href").ok_or(INVALID)?;
    let (route, key) = viewer_link(site, &url)?;
    if route != expected {
        return Err(DENIED.into());
    }
    Ok(key.into())
}

fn pages(site: &Site, part: &str) -> ResultOf<Vec<String>> {
    let chapter = id(part.split_once("/chapter/").ok_or(DENIED)?.1)?;
    let path = format!("mview2.php?id={chapter}");
    let doc = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
    doc.select(".fmans_image-view img[data-original]")?
        .iter()
        .map(|img| links::absolute(site, &path, &img.attr("data-original").ok_or(INVALID)?))
        .collect()
}

fn episode(name: &str) -> Option<f32> {
    for (i, _) in name.match_indices('화') {
        let prefix = name[..i].trim_end_matches(|c: char| c.is_whitespace() || c == '-');
        let digits = prefix
            .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
            .next()?;
        if let Ok(n) = digits.parse::<f32>()
            && n.is_finite()
        {
            return Some(n);
        }
    }
    None
}

fn document(site: &Site, key: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!(
        "{}/mview1.php?id={}",
        site.base(),
        id(key)?
    ))?)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        fields(C::COMICTT).iter().map(|f| f.definition()).collect()
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        filter: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        if listing == "search" && (q.contains("://") || q.starts_with("//")) {
            let site = self.site();
            if !q
                .strip_prefix(site.base())
                .is_some_and(|path| path.starts_with('/'))
            {
                return Err(DENIED.into());
            }
            let (route, key) = viewer_link(site, q)?;
            let parent = if route == "mview2.php" {
                // The public episode document names its series. Do not read
                // or persist cookies or copy any other query parameters.
                let url = format!("{}/mview2.php?id={key}", site.base());
                let raw = Node::parse(&get(&url)?)?
                    .select_first("#cookies_toonnum")?
                    .and_then(|node| node.attr("value"))
                    .ok_or(DENIED)?;
                id(&raw)?.to_owned()
            } else {
                key.to_owned()
            };
            let book = self.details(&parent)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: book.key,
                    title: book.title,
                    author: book.author,
                    cover_url: book.cover_url,
                }],
                has_next_page: false,
            });
        }
        let path = match listing {
            "popular" => "mlist.php?odtype=hits".into(),
            "latest" => "mlist.php".into(),
            "search" if !q.is_empty() => format!("search.php?keyword={}", enc(q)),
            "search" => {
                let mut params = vec![];
                for f in fields(C::COMICTT) {
                    let default = if f.id == "odtype" { "hits" } else { "" };
                    params.push(format!(
                        "{}={}",
                        f.id,
                        f.selected(filter)?.unwrap_or(default)
                    ));
                }
                format!("mlist.php?{}", params.join("&"))
            }
            _ => return Err(UNSUPPORTED.into()),
        };
        let site = self.site();
        let doc = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
        let (row, name) = if C::COMICTT {
            (".manga-card", ".manga-title")
        } else {
            (
                ".fmans_webtoon-list li a[href*='mview1.php']",
                ".fmans_subject",
            )
        };
        let mut books = vec![];
        for card in doc.select(row)? {
            let key = if C::COMICTT {
                let click = card.attr("onclick").ok_or(INVALID)?;
                let arg = click.split_once("id=").ok_or(INVALID)?.1;
                id(arg
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .ok_or(INVALID)?)?
                .to_string()
            } else {
                href(site, &card, "mview1.php")?
            };
            books.push(BookItem {
                key,
                title: card.select_first(name)?.ok_or(INVALID)?.text(),
                author: None,
                cover_url: card
                    .select_first("img")?
                    .and_then(|n| links::absolute(site, &path, &n.attr("data-original")?).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let site = self.site();
        let doc = document(site, key)?;
        let (section, name, genre, desc, cover) = if C::COMICTT {
            (
                ".episode-info-inner",
                ".episode-title",
                ".episode-genre",
                ".episode-synopsis",
                ".episode-thumbnail img",
            )
        } else {
            (
                ".fmans_text-box",
                "h1",
                ".fmans_sub",
                ".fmans_txt",
                ".fmans_img-box img",
            )
        };
        let info = doc.select_first(section)?.ok_or(INVALID)?;
        let title = info.select_first(name)?.ok_or(INVALID)?.text();
        let tags = info
            .select_first(genre)?
            .map(|n| n.text())
            .unwrap_or_default();
        let genres = tags
            .split(if C::COMICTT { ' ' } else { '/' })
            .map(|s| s.trim().trim_start_matches('#'))
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        Ok(BookDetails {
            description: info
                .select_first(desc)?
                .map(|n| n.text())
                .filter(|s| *s != title),
            key: key.into(),
            title,
            genres,
            author: None,
            status: None,
            cover_url: doc
                .select_first(cover)?
                .and_then(|n| links::absolute(site, "mview1.php", &n.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let doc = document(self.site(), key)?;
        let (selector, label) = if C::COMICTT {
            (".episode-list a[href*='mview2.php']", ".episode-number")
        } else {
            (
                ".fmans_webtoon-bbs-list li a[href*='mview2.php']",
                ".fmans_subject",
            )
        };
        let mut items = vec![];
        let mut seen = std::collections::BTreeSet::new();
        let date = if C::COMICTT {
            ".episode-date"
        } else {
            ".fmans_date"
        };
        let mut highest = 0.0_f32;
        let mut offset = 0.0_f32;
        for a in doc.select(selector)?.iter().rev() {
            let episode_id = href(self.site(), a, "mview2.php")?;
            if !seen.insert(episode_id.clone()) {
                continue;
            }
            let title = a.select_first(label)?.ok_or(INVALID)?.text();
            let number = episode(&title).map(|n| {
                if n <= 1.0 && highest - offset > 1.0 {
                    offset = highest;
                }
                let distance = |v: f32| (v - highest - 1.0).abs();
                let adjusted = if distance(n) <= distance(n + offset) {
                    n
                } else {
                    n + offset
                };
                highest = highest.max(adjusted);
                adjusted
            });
            items.push(ChapterItem {
                key: chapter_key(key, &episode_id),
                title,
                number,
                date_upload: a.select_first(date)?.and_then(|node| {
                    time::timestamp(&format!("{}T00:00:00+09:00", node.text().trim()))
                }),
            });
        }
        Ok(items)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        pages(self.site(), part)
    }

    fn listed_pages(&self, _: &str, row: &ChapterItem) -> ResultOf<Vec<(String, Option<String>)>> {
        // The shared resolver has just matched this row in the current index.
        Ok(pages(self.site(), &row.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episodes_keep_fractional_and_special_numbers_distinct() {
        assert_eq!(episode("외전 1.5 화"), Some(1.5));
        assert_eq!(episode("제 12-화"), Some(12.0));
        assert_eq!(episode("특별편"), None);
    }
}
