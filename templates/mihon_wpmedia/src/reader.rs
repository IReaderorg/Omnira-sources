use super::*;
fn mangack_pages<C: Config>(part: &str) -> ResultOf<Vec<String>> {
    let slug = part.split_once("/chapter/").ok_or(DENIED)?.1;
    let result = api(
        C::site(),
        &format!("chapter?slug={}&_fields=id%2Ccontent", enc(slug)),
    )?;
    pages::<C>(&result[0])
}

impl<C: Config> Reader for Posts<C> {
    const VERSION: u32 = match C::MODE {
        Mangack => 2,
        _ => 1,
    };

    fn listed_pages(
        &self,
        work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        if C::MODE != Mangack {
            return self.illustrated_pages(work, &chapter.key);
        }
        Ok(mangack_pages::<C>(&chapter.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }

    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        match C::MODE {
            Four => vec![],
            Bara => vec![LANG.definition(), TYPES.definition()],
            Gao => vec![text("category", "Category ID")],
            Mangack => vec![
                FILTERS[0].definition(),
                FILTERS[1].definition(),
                FILTERS[2].definition(),
                FilterDef::Toggle {
                    id: "asc".into(),
                    label: "Ascending".into(),
                    default: false,
                },
                text("realised", "Year"),
                text("Genres", "Include genres"),
                text("Genres_exclude", "Exclude genres"),
            ],
        }
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let site = self.site();
        let mut books = vec![];
        if C::MODE == Mangack && listing == "latest" {
            let path = if page == 1 {
                "updates/".into()
            } else {
                format!("updates/page/{page}/")
            };
            let d = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
            for card in d.select(".latestmanga .Latest_chapter_update")? {
                let Some(a) = card.select_first("a[href*='/manga/']")? else {
                    continue;
                };
                let key = key_manga(site, &a.attr("href").ok_or(INVALID)?)?;
                let title = a
                    .attr("title")
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| a.text());
                let cover_url = card
                    .select_first("img")?
                    .as_ref()
                    .and_then(img)
                    .and_then(|s| links::absolute(site, &path, &s).ok());
                books.push(BookItem {
                    key,
                    title,
                    cover_url,
                    author: None,
                });
            }
            return Ok(BookPage {
                books,
                has_next_page: d
                    .select_first(".pagination a.next, a.next.page-numbers")?
                    .is_some(),
            });
        }
        if let Some(path) = q.strip_prefix(&format!("{}/", site.base())) {
            let key = match C::MODE {
                Mangack => key_manga(site, q)?,
                Gao => id(path
                    .trim_end_matches('/')
                    .strip_prefix('g')
                    .and_then(|s| s.strip_suffix(".html"))
                    .ok_or(DENIED)?)?
                .to_string(),
                Bara if path.starts_with("?p=") => id(&path[3..])?.to_string(),
                Bara | Four => {
                    safe_path(path)?;
                    let slug = path
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .ok_or(DENIED)?
                        .trim_end_matches(".html");
                    let data = if C::MODE == Four {
                        response_json(&get(&format!(
                            "{}/index.php?rest_route=%2Fwp%2Fv2%2Fposts&slug={}&_embed=1",
                            site.base(),
                            enc(slug)
                        ))?)?
                    } else {
                        api(
                            site,
                            &format!(
                                "posts?slug={}&_embed=wp%3Aterm&_fields=id%2Ctitle%2Cdate_gmt%2Cyoast_head_json.og_image%2C_links.wp%3Aterm%2C_embedded",
                                enc(slug)
                            ),
                        )?
                    };
                    data[0]["id"].as_u64().ok_or(DENIED)?.to_string()
                }
            };
            let b = self.details(&key)?;
            books.push(BookItem {
                key,
                title: b.title,
                author: b.author,
                cover_url: b.cover_url,
            });
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let result = response(&url::<C>(listing, q, page, fields)?)?;
        let last = result
            .headers
            .iter()
            .find(|v| v.0.eq_ignore_ascii_case("X-WP-TotalPages"))
            .and_then(|v| v.1.parse::<u32>().ok())
            .unwrap_or(page);
        let data = response_json(&result.body)?;
        for row in data.as_array().ok_or(INVALID)? {
            if row["content"]["protected"] == true
                || (C::MODE == Bara
                    && row["categories"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|v| matches!(v.as_u64(), Some(115 | 146 | 345))))
            {
                continue;
            }
            books.push(item::<C>(row)?);
        }
        Ok(BookPage {
            books,
            has_next_page: page < last,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        if C::MODE == Mangack {
            return manga_details(self.site(), key);
        }
        let row = post::<C>(key)?;
        let b = item::<C>(&row)?;
        let mut authors = vec![];
        let mut genres = vec![];
        let mut languages = vec![];
        for t in terms(&row) {
            let name = decode(t["name"].as_str().ok_or(INVALID)?)?;
            if C::MODE == Bara {
                if t["taxonomy"] != "category" {
                    continue;
                }
                let code = t["id"].as_u64().ok_or(INVALID)?.to_string();
                if LANG.options.iter().any(|v| v.1 == code) {
                    languages.push(name);
                    continue;
                }
                if !TYPES.options.iter().any(|v| v.1 == code) {
                    authors.push(name);
                    continue;
                }
            }
            if !genres.contains(&name) {
                genres.push(name);
            }
        }
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            description: (!languages.is_empty()).then(|| languages.join(", ")),
            genres,
            status: Some("Completed".into()),
            cover_url: b.cover_url,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        if C::MODE != Mangack {
            let row = post::<C>(key)?;
            let date = row["date_gmt"].as_str().or_else(|| row["date"].as_str());
            let date_upload =
                date.and_then(|s| time::timestamp(s).or_else(|| time::timestamp(&format!("{s}Z"))));
            return Ok(vec![ChapterItem {
                key: chapter_key(key, "gallery"),
                title: "Gallery".into(),
                number: Some(1.),
                date_upload,
            }]);
        }
        let (d, now) = doc(key, self.site())?;
        let mut chapters = vec![];
        for li in d.select("ul.chapterslist li")? {
            let a = li
                .select_first("a.title, a[href*='/chapter/']")?
                .ok_or(INVALID)?;
            let path = links::path(
                self.site(),
                &format!("manga/{key}/"),
                &a.attr("href").ok_or(INVALID)?,
            )?;
            let slug = path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .ok_or(INVALID)?;
            safe_path(slug)?;
            let date_upload = li
                .select_first(".entry-date")?
                .and_then(|v| relative(now, &v.text()));
            chapters.push(ChapterItem {
                key: chapter_key(key, slug),
                title: a.text().split_whitespace().collect::<Vec<_>>().join(" "),
                number: None,
                date_upload,
            });
        }
        chapters.reverse();
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if C::MODE == Mangack {
            if !self.chapters(key)?.iter().any(|v| v.key == part) {
                return Err(DENIED.into());
            }
            return mangack_pages::<C>(part);
        }
        if chapter_key(key, "gallery") != part {
            return Err(DENIED.into());
        }
        let details = post::<C>(key)?;
        if C::MODE == Four {
            return pages::<C>(&details);
        }
        pages::<C>(&api(self.site(), &format!("posts/{key}?_fields=content"))?)
    }
}
