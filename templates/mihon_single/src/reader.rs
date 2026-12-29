use super::*;
impl<C: Config> Reader for Single<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        if C::DIRECTORY {
            return vec![
                KOMIX.definition(),
                ORDER.definition(),
                text("category", "Category"),
                text("tag", "Tag"),
                text("studio", "Studio"),
                FilterDef::Toggle {
                    id: "best".into(),
                    label: "Best".into(),
                    default: false,
                },
            ];
        }
        let mut filters = vec![LANG.definition(), SORT.definition()];
        filters.extend(TERMS.iter().map(|(id, label)| text(id, label)));
        filters
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        match key.split('/').next() {
            Some("all") | None => "multi",
            Some(v) => v,
        }
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let site = C::site();
        let lang = if C::DIRECTORY {
            KOMIX.selected(f)?.unwrap_or("en")
        } else {
            LANG.selected(f)?.unwrap_or("all")
        };
        let q = q.trim();
        let mut direct = q
            .strip_prefix(&format!("{}/", site.base()))
            .map(String::from);
        if !C::DIRECTORY
            && let Some(s) = q.strip_prefix("id:")
        {
            direct = Some(format!("d/{}", s.trim()));
        }
        if let Some(d) = direct {
            let key = format!("{lang}/{d}");
            let b = self.details(&key)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let (p, cards, names, cover, next) = if C::DIRECTORY {
            (
                directory(list, lang, q, page, f)?,
                "#sorting_block_box ~ ul#comix_directory > li.comix",
                ".comix_title",
                "img.comix_img",
                "a.pstr-next",
            )
        } else {
            (
                doujin(list, lang, q, page, f)?,
                "a[href*='/d/']",
                ".title",
                ".cover img",
                "a[rel=next]",
            )
        };
        let doc = html::<C>(&p)?;
        let mut books = vec![];
        for row in doc.select(cards)? {
            let Some(n) = row.select_first(names)? else {
                continue;
            };
            let href = if C::DIRECTORY {
                row.select_first("a[href]")?.and_then(|a| a.attr("href"))
            } else {
                row.attr("href")
            };
            let Some(href) = href else { continue };
            let key = format!("{lang}/{}", links::path(site, &p, &href)?);
            if path::<C>(&key).is_err() {
                continue;
            }
            let cover_url = row
                .select_first(cover)?
                .and_then(|img| image::<C>(&p, img).ok());
            books.push(BookItem {
                key,
                title: title::<C>(n.text()),
                author: None,
                cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first(next)?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let p = path::<C>(key)?;
        let doc = html::<C>(p)?;
        let (name, authors, genres, description, cover_url) = if C::DIRECTORY {
            let info = doc
                .select_first("#comix_description .right_box")?
                .ok_or(INVALID)?;
            let authors = tags(&info, "a[href*='/studios/']")?;
            let genres = tags(&info, "a[href*='/categories/'],a[href*='/tag_pagex/']")?;
            let cover = doc
                .select_first("meta[property='og:image']")?
                .and_then(|n| n.attr("content"))
                .and_then(|s| links::absolute(C::site(), p, &s).ok());
            let mut lines = vec![];
            if let Some(n) = info.select_first(".info_box > p:not(#image-count)")? {
                lines.push(n.text());
            }
            if allowed(&doc).is_err()
                && let Some(n) = doc.select_first("#caution_box p")?
            {
                lines.push(n.text());
            }
            (
                info.select_first("h1")?,
                authors,
                genres,
                lines.join("\n"),
                cover,
            )
        } else {
            let mut authors = tags(&doc, "#main-info a[href*='/groups/']")?;
            if authors.is_empty() {
                authors = tags(&doc, "#main-info a[href*='/artists/']")?;
            }
            let mut genres = tags(&doc, "#main-info .tag-tags a.name")?;
            genres.sort();
            let mut lines = vec![];
            for kind in ["language", "category", "groups", "series", "characters"] {
                let names = tags(&doc, &format!("#main-info a[href*='/{kind}/']"))?;
                if !names.is_empty() {
                    lines.push(format!("{kind}: {}", names.join(", ")));
                }
            }
            let cover = doc
                .select_first("#main-info img")?
                .and_then(|n| image::<C>(p, n).ok());
            (
                doc.select_first("#main-info h1")?,
                authors,
                genres,
                lines.join("\n"),
                cover,
            )
        };
        Ok(BookDetails {
            key: key.into(),
            title: title::<C>(name.ok_or(INVALID)?.text()),
            cover_url,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            genres,
            description: (!description.is_empty()).then_some(description),
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let doc = html::<C>(path::<C>(key)?)?;
        allowed(&doc)?;
        let date_upload = if C::DIRECTORY {
            let mut date = None;
            for row in doc.select(".right_box li")? {
                if row.select_first("img[data-src$='/date.svg']")?.is_some() {
                    date = row
                        .select_first(".cifra-info-set")?
                        .and_then(|n| time::timestamp(&format!("{}T00:00:00Z", n.text())));
                    break;
                }
            }
            date
        } else {
            doc.select_first("#main-info time")?
                .and_then(|n| n.attr("datetime"))
                .and_then(|s| time::timestamp(&s))
        };
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: "Chapter".into(),
            number: None,
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "1") {
            return Err(DENIED.into());
        }
        let p = path::<C>(key)?;
        let doc = html::<C>(p)?;
        allowed(&doc)?;
        let selector = if C::DIRECTORY {
            "ul#comix_pages_ul > li img[data-src]"
        } else {
            "#thumbnail-gallery .single-thumb a > img"
        };
        doc.select(selector)?
            .into_iter()
            .map(|n| image::<C>(p, n))
            .collect()
    }
}
