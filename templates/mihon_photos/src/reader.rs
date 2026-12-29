use super::*;
impl<C: Config> Reader for Photos<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        match C::KIND {
            Viewer => vec![LANG.definition(), VIEWER.definition()],
            Tele => vec![TELE.definition()],
            Bao => vec![BAO.definition()],
        }
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let lang = if C::KIND == Viewer {
            LANG.selected(f)?.unwrap_or("pt-BR")
        } else {
            "multi"
        };
        let site = origin::<C>(lang)?;
        if C::KIND == Tele && list == "popular" {
            return popular(&site, page);
        }
        let q = q.trim();
        let target = q.strip_prefix(&format!("{}/", site.base())).or_else(|| {
            if C::KIND == Tele {
                q.strip_prefix("https://www.cosplaytele.com/")
            } else {
                None
            }
        });
        if let Some(path) = target {
            safe_path(path)?;
            if !path.starts_with("category/") && !path.starts_with("tag/") {
                let p = if C::KIND == Viewer {
                    format!("{}/", path.split('/').next().ok_or(DENIED)?)
                } else {
                    path.into()
                };
                let b = self.details(&format!("{lang}/{p}"))?;
                return Ok(BookPage {
                    books: vec![BookItem {
                        key: b.key,
                        title: b.title,
                        cover_url: b.cover_url,
                        author: b.author,
                    }],
                    has_next_page: false,
                });
            }
        }
        let route = route::<C>(page, if target.is_some() { "" } else { q }, f, target)?;
        lists::<C>(&site, lang, &route)
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (site, p, d) = post::<C>(key)?;
        let (sel, genres, cover) = match C::KIND {
            Bao => ("h2.box-mt-output", ".it-categories a", BAO_IMG),
            Viewer => (
                ".post_title span",
                ".tdCategory a, .tdTag a",
                "meta[property='og:image']",
            ),
            Tele => (
                ".entry-title",
                "#main a[href*='/category/'],#main a[href*='/tag/']",
                "",
            ),
        };
        let mut title = d.select_first(sel)?.ok_or(INVALID)?.text();
        if C::KIND == Bao {
            title = title.trim_start_matches("BaoBua.Net: ").into();
            if let Some((a, b)) = title.rsplit_once(" | Page ")
                && b.contains('/')
                && b.bytes().all(|b| b.is_ascii_digit() || b == b'/')
            {
                title = a.into();
            }
        }
        let genres = d
            .select(genres)?
            .into_iter()
            .map(|n| n.text().trim_start_matches(['#', '@']).into())
            .collect();
        let cover_url = if cover.is_empty() {
            None
        } else {
            d.select_first(cover)?
                .and_then(|n| n.attr(if C::KIND == Viewer { "content" } else { "src" }))
                .and_then(|v| photo::<C>(&site, p, &v).ok())
        };
        let mut author = None;
        let description = match C::KIND {
            Viewer => {
                let artists = d
                    .select(".tdArtist a")?
                    .iter()
                    .map(|n| n.text().trim_start_matches(['#', '@']).to_owned())
                    .collect::<Vec<_>>();
                if !artists.is_empty() {
                    author = Some(artists.join(", "));
                }
                d.select_first(".description")?.map(|n| n.text())
            }
            Tele => Some(title.clone()),
            Bao => None,
        };
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            genres,
            cover_url,
            description,
            status: (C::KIND != Viewer).then(|| "Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (_, _, d) = post::<C>(key)?;
        let date_upload = match C::KIND {
            Tele => d
                .select_first("time.updated")?
                .and_then(|n| n.attr("datetime"))
                .and_then(|v| {
                    v.get(..10)
                        .and_then(|s| time::timestamp(&format!("{s}T00:00:00Z")))
                }),
            Bao => d
                .outer_html()
                .split_once("\"datePublished\":\"")
                .and_then(|v| v.1.split('"').next())
                .and_then(time::timestamp),
            Viewer => {
                if d.select_first(PAGES)?.is_none() {
                    return Ok(vec![]);
                }
                viewer_date(&d)?
            }
        };
        Ok(vec![ChapterItem {
            key: chapter_key(key, "gallery"),
            title: if C::KIND == Viewer {
                "Chapter".into()
            } else {
                "Gallery".into()
            },
            number: (C::KIND == Bao).then_some(0.),
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "gallery") {
            return Err(DENIED.into());
        }
        let (site, path, mut d) = post::<C>(key)?;
        let mut pages = vec![];
        if C::KIND == Viewer {
            let links = d.select(PAGES)?;
            if links.len() > 6 {
                return Err(LIMIT.into());
            }
            for a in links {
                let p = links::path(&site, path, &a.attr("href").ok_or(INVALID)?)?;
                let viewer = doc(&site, &p)?;
                let raw = if viewer.select_first("video#img_gallery_big")?.is_some() {
                    viewer
                        .select_first("meta[property='og:image']")?
                        .and_then(|n| n.attr("content"))
                } else {
                    viewer
                        .select_first("#img_gallery_big")?
                        .and_then(|n| n.attr("src"))
                };
                pages.push(links::absolute(&site, &p, &raw.ok_or(INVALID)?)?);
            }
            return Ok(pages);
        }
        let mut p = path.to_string();
        if C::KIND == Bao
            && let Some(raw) = d
                .select_first("link[rel=canonical]")?
                .and_then(|n| n.attr("href"))
        {
            p = links::path(&site, path, &raw)?;
            if p != path {
                d = doc(&site, &p)?;
            }
        }
        let mut seen = BTreeSet::new();
        loop {
            if !seen.insert(p.clone()) {
                return Err(INVALID.into());
            }
            for n in d.select(if C::KIND == Tele {
                ".gallery-item img"
            } else {
                BAO_IMG
            })? {
                pages.push(photo::<C>(&site, &p, &n.attr("src").ok_or(INVALID)?)?);
            }
            if C::KIND != Bao {
                break;
            }
            let Some(raw) = d
                .select("a.page-numbers")?
                .iter()
                .find(|n| n.text().contains("Next"))
                .and_then(|n| n.attr("href"))
            else {
                break;
            };
            if seen.len() >= 6 {
                return Err(LIMIT.into());
            }
            p = links::path(&site, &p, &raw)?;
            d = doc(&site, &p)?;
        }
        Ok(pages)
    }
}
