use super::*;

fn jun(site: &Site, key: &str, doc: &Node) -> ResultOf<Vec<String>> {
    if let Some(body) = doc.select_first(".news-body")? {
        return body
            .select("img")?
            .iter()
            .map(|n| links::absolute(site, key, &image_attr(n)?))
            .collect();
    }
    let count = doc
        .select(".pages a")?
        .iter()
        .filter_map(|n| n.text().parse::<u32>().ok())
        .max()
        .unwrap_or(1);
    if count > 24 {
        return Err(LIMIT.into());
    }
    let mut ajax = None;
    for node in doc.select("script")? {
        let raw = script(&node)?;
        if !raw.contains("pc_cid") {
            continue;
        }
        let get_id = |k: &str| {
            raw.split_once(k)
                .and_then(|v| v.1.split(';').next())
                .and_then(|v| v.trim().parse::<u64>().ok())
                .ok_or(INVALID)
        };
        ajax = Some((get_id("pc_cid = ")?, get_id("pc_id = ")?));
        break;
    }
    let (dir, file) = key.rsplit_once('/').ok_or(INVALID)?;
    let base = file.strip_suffix(".html").ok_or(INVALID)?;
    let slug = base.rsplit_once('-').map(|v| v.0).unwrap_or(base);
    let mut pages = vec![];
    for i in 1..=count {
        if let Some((cat, id)) = ajax {
            if i == 1
                && let Some(n) = doc.select_first(".pictures img")?
                && let Ok(src) = image_attr(&n)
            {
                pages.push(links::absolute(site, key, &src)?);
                continue;
            }
            let url = format!(
                "{}/ajax_{dir}/{slug}-{i}.html?ajax=1&catid={cat}&conid={id}",
                site.base()
            );
            let data = json(&get(&url)?)?;
            let img = Node::parse(data["pic"].as_str().ok_or(INVALID)?)?
                .select_first("img")?
                .ok_or(INVALID)?;
            pages.push(links::absolute(site, "", &img.attr("src").ok_or(INVALID)?)?);
        } else {
            let path = if i == 1 {
                format!("{dir}/{slug}.html")
            } else {
                format!("{dir}/{slug}-{i}.html")
            };
            let img = if path == key {
                doc.select_first(".pictures img")?
            } else {
                html(site, &path)?.select_first(".pictures img")?
            }
            .ok_or(INVALID)?;
            pages.push(links::absolute(site, &path, &image_attr(&img)?)?);
        }
    }
    Ok(pages)
}
fn foam(site: &Site, mut path: String, mut doc: Node) -> ResultOf<Vec<String>> {
    let mut seen = BTreeSet::new();
    let mut pages = vec![];
    loop {
        if seen.len() >= 12 || !seen.insert(path.clone()) {
            return Err(LIMIT.into());
        }
        for a in doc.select(".imageclick-imgbox")? {
            pages.push(links::absolute(
                site,
                &path,
                &a.attr("href").ok_or(INVALID)?,
            )?);
        }
        let Some(href) = doc
            .select_first(".page-numbers[title='Next page']")?
            .and_then(|a| a.attr("href"))
        else {
            break;
        };
        let next = links::path(site, &path, &href)?;
        if !next
            .as_bytes()
            .windows(3)
            .any(|v| v[0].is_ascii_digit() && v[1] == b'_' && v[2].is_ascii_digit())
        {
            break;
        }
        path = next;
        doc = html(site, &path)?;
    }
    Ok(pages)
}
fn load<C: Config>(key: &str) -> ResultOf<Node> {
    if !C::site().nsfw || path::<C>("", &format!("/{key}"))? != key {
        return Err(DENIED.into());
    }
    html(C::site(), key)
}
impl<C: Config> Reader for Album<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        if C::MODE != Photos {
            "multi"
        } else if key.starts_with("zh-hans/") {
            "zh-Hans"
        } else {
            "zh-Hant"
        }
    }
    fn filters(&self) -> Vec<FilterDef> {
        match C::MODE {
            Jun => vec![
                text("tag", "Tag"),
                text("model", "Model"),
                text("group", "Group"),
                CATEGORY.definition(),
                ORDER.definition(),
            ],
            Sets => vec![SORT.definition(), ORIGIN.definition()],
            Photos => vec![
                LANG.definition(),
                PHOTOS.definition(),
                text("category", "Category ID"),
            ],
            _ => vec![],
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
        if matches!(C::MODE, Sets | Jj) && q.starts_with(&format!("{}/", self.site().base())) {
            let p = q.strip_prefix(self.site().base()).ok_or(DENIED)?;
            if p.starts_with("/sets/") || p.starts_with("/post/") {
                let item = self.details(&path::<C>("", p)?)?;
                return Ok(BookPage {
                    books: vec![BookItem {
                        key: item.key,
                        title: item.title,
                        author: item.author,
                        cover_url: item.cover_url,
                    }],
                    has_next_page: false,
                });
            }
        }
        let p = route::<C>(listing, q, page, fields)?;
        if C::MODE == Jj {
            jj::<C>(&p, page, q)
        } else {
            cards::<C>(&p)
        }
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = load::<C>(key)?;
        let head = match C::MODE {
            Jj => "h1.fh5co-article-title",
            Jun => ".news-title, .title",
            Sets => "h1",
            Foam | Photos => "title",
        };
        let mut title = doc.select_first(head)?.ok_or(INVALID)?.text();
        let (mut author, mut description, mut cover_url) = (None, None, None);
        let mut genres = vec![];
        match C::MODE {
            Sets => {
                let g = gallery(&doc)?;
                title = title.replacen(" · ", ": ", 1);
                author = g["author"]["name"].as_str().map(String::from);
                description = g["description"].as_str().map(String::from);
                cover_url = g["image"][0]
                    .as_str()
                    .and_then(|s| self.site().image(s).ok());
                genres = doc
                    .select("[data-testid=set-tags] a")?
                    .iter()
                    .map(|v| v.text())
                    .collect();
            }
            Jun => {
                description = Some(
                    doc.select(".news-info, .picture-details, .introduce")?
                        .iter()
                        .map(|v| v.text())
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
                genres = doc
                    .select(".relation_tags > a")?
                    .iter()
                    .map(|v| v.text())
                    .collect();
            }
            Jj => {
                title = title.trim_end_matches(" - JJCOS").trim().into();
                cover_url = doc
                    .select_first("#post-content img, article img")?
                    .and_then(|n| links::absolute(self.site(), key, &n.attr("src")?).ok());
                for a in doc.select(".tag-container a.tag")? {
                    let tag = a.text().trim_start_matches('#').trim().to_string();
                    if !tag.is_empty() && !genres.contains(&tag) {
                        genres.push(tag);
                    }
                }
            }
            Foam | Photos => {}
        }
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            description,
            cover_url,
            genres,
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let doc = load::<C>(key)?;
        let raw = match C::MODE {
            Jj => doc
                .select_first("meta[property='article:published_time']")?
                .and_then(|n| n.attr("content"))
                .or(doc
                    .select_first(".breadcrumb-item.date-overlay")?
                    .map(|n| n.text())),
            Foam => doc.select_first("span.image-info-time")?.map(|n| {
                n.text()
                    .chars()
                    .skip(1)
                    .collect::<String>()
                    .replace('.', "-")
            }),
            Jun => doc
                .select(".base-info span")?
                .iter()
                .find_map(|n| n.text().split_once("日期:").map(|v| v.1.trim().to_owned())),
            _ => None,
        };
        let date_upload = raw.and_then(|s| {
            time::timestamp(&s.replace(' ', "T"))
                .or_else(|| time::timestamp(&format!("{}Z", s.replace(' ', "T"))))
                .or_else(|| time::timestamp(&format!("{s}T00:00:00Z")))
        });
        Ok(vec![ChapterItem {
            key: chapter_key(key, "gallery"),
            title: "Gallery".into(),
            number: Some(0.),
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "gallery") {
            return Err(DENIED.into());
        }
        let site = self.site();
        let doc = load::<C>(key)?;
        match C::MODE {
            Jj | Photos => {
                let sel = if C::MODE == Jj {
                    "#post-content img, article #post-content img, article p img"
                } else {
                    "#content img"
                };
                let mut pages = vec![];
                let mut seen = BTreeSet::new();
                for img in doc.select(sel)? {
                    let raw = img
                        .attr("src")
                        .filter(|v| !v.is_empty())
                        .or_else(|| img.attr("data-src"))
                        .ok_or(INVALID)?;
                    let url = links::absolute(site, key, &raw)?;
                    if C::MODE != Jj || seen.insert(url.clone()) {
                        pages.push(url);
                    }
                }
                Ok(pages)
            }
            Sets => gallery(&doc)?["image"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .map(|v| site.image(v.as_str().ok_or(INVALID)?))
                .collect(),
            Foam | Jun => {
                let link = if C::MODE == Foam {
                    "link[rel=canonical]"
                } else {
                    ".position a:last-child"
                };
                let p = doc
                    .select_first(link)?
                    .and_then(|n| n.attr("href"))
                    .filter(|v| !v.is_empty())
                    .map(|h| path::<C>(key, &h))
                    .transpose()?
                    .unwrap_or_else(|| key.to_string());
                let d = if p == key { doc } else { html(site, &p)? };
                if C::MODE == Foam {
                    foam(site, p, d)
                } else {
                    jun(site, &p, &d)
                }
            }
        }
    }
}
