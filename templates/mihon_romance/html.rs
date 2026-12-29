//! Static HTML readers. Each extension supplies its own routes and layout.
//! Apache-2.0, adapted from the Keiyoushi sources credited at the guest root.
use crate::{reader::*, shared::*, MODULE, SITE, CONFIG};
use std::collections::BTreeSet;

pub struct Layout {
    pub routes: [&'static str; 3],
    pub cards: [&'static str; 4],
    pub next: &'static str,
    pub prefix: &'static str,
    pub info: [&'static str; 6],
    pub chapters: [&'static str; 4],
    pub images: [&'static str; 2],
    pub filters: &'static [(&'static str, &'static str)],
    pub ascending: bool,
}

pub fn filters() -> Vec<FilterDef> { option_fields(CONFIG.filters) }

pub fn validate(path: &str) -> ResultOf<()> {
    if path.contains("/episode/") || !path.starts_with(CONFIG.prefix) || path == CONFIG.prefix ||
        local_path(&format!("{SITE}/{path}"))? != path { return Err(DENIED.into()); }
    Ok(())
}

fn form(url: &mut String, f: &[FilterValue]) -> ResultOf<()> {
    for input in f.iter().filter(|v| !v.value.trim().is_empty()) {
        if MODULE == "omniscientscan" || input.id.starts_with('_') { continue; }
        if MODULE == "montetai" && input.id == "options" {
            let doc = page(&format!("{SITE}/obras/"))?;
            let selects = doc.select("form.mtv-filters select")?;
            for pair in input.value.split(',') {
                let (field, value) = pair.trim().split_once('=').ok_or(BAD)?;
                let node = selects.iter().find(|s| s.attr("name").as_deref() == Some(field)).ok_or(BAD)?;
                let opt = node.select("option")?.into_iter().find(|v|
                    v.text().trim() == value || v.attr("value").as_deref() == Some(value)).ok_or(BAD)?;
                parameter(url, field, &opt.attr("value").ok_or(BAD)?);
            }
        } else if input.id.ends_with("[]") {
            for token in input.value.split(',') { parameter(url, &input.id, token.trim()); }
        } else { parameter(url, &input.id, input.value.trim()); }
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let tpl = CONFIG.routes[match mode { "popular" => 0, "latest" => 1, _ => 2 }];
    if tpl.is_empty() { return Err(UNSUPPORTED.into()); }
    if n != 1 && !tpl.contains("{page") && !matches!(MODULE, "dassouscan" | "montetai" | "hentaifusion") {
        return Ok(BookPage { books: vec![], has_next_page: false });
    }
    let mut url = format!("{SITE}{}", params(tpl, n, q));
    if mode == "search" {
        let category = filter_text(f, "_category");
        if !category.is_empty() && (q.is_empty() || MODULE == "brasilhentai") {
            let slug = clean(category)?;
            let paging = params("{paged}",n,"");
            url = match MODULE {
                "brasilhentai" => format!("{SITE}/category/{slug}/page/{n}/"),
                "hentaiyaoi" | "superhq" | "hentaifusion" => format!("{SITE}/category/{slug}/{paging}"),
                _ => return Err(BAD.into()),
            };
        }
        if MODULE == "hentaifusion" && n > 1 && category.is_empty() { parameter(&mut url,"paged",&n.to_string()); }
        if MODULE == "hentaicomics" && q.is_empty() { return Ok(BookPage { books: vec![], has_next_page: false }); }
        if MODULE == "fenixproject" && q.is_empty() { url = format!("{SITE}/manhwas?pagina={n}"); }
        if MODULE == "exhentainetbr" && q.is_empty() && !filter_text(f,"letra").is_empty() {
            url = format!("{SITE}/lista-de-mangas");
        }
        if MODULE == "pointzerotoons" && filter_text(f,"order").is_empty() { parameter(&mut url,"order","popular"); }
        if MODULE == "montetai" && !q.is_empty() { parameter(&mut url, "s", q); }
        if MODULE == "spnmanga" && filter_text(f, "sort").is_empty() { parameter(&mut url, "sort", "popular"); }
        form(&mut url, f)?;
    }
    if MODULE == "montetai" { parameter(&mut url, "mt_page", &n.to_string()); }
    if MODULE == "dassouscan" && n > 1 { parameter(&mut url, "page", &n.to_string()); }
    if MODULE == "hentaifusion" || MODULE == "superhq" {
        if let Some((path, query)) = url.split_once('?') {
            if path.ends_with('/') && path.contains("/page/") { url = format!("{}?{query}",path.trim_end_matches('/')); }
        } else if url.ends_with('/') && url.contains("/page/") { url.pop(); }
    }
    if MODULE == "enchiladascan" {
        let data = json(&url)?;
        let mut books = vec![];
        for item in array(&data["items"])? {
            let name = required(&item["title"])?;
            if !name.to_lowercase().contains(&q.to_lowercase()) { continue; }
            let path = route(&url,required(&item["post_url"])?)?;
            let art = string(&item["portada"]).map(|v| format!("{SITE}{v}"));
            books.push(book(&path,name,art.as_deref())?);
        }
        return Ok(BookPage { books, has_next_page: false });
    }
    let doc = page(&url)?;
    let [mut rows, mut link, title, mut cover_rule] = CONFIG.cards;
    if MODULE == "furyosquad" && mode == "latest" {
        rows = "table.table-striped tr";
        link = "span.fs-comic-title a@href";
        cover_rule = "img.fs-chap-img@src";
    }
    if MODULE == "eternalmangas" && mode == "popular" { rows = "a.em-popular-card"; }
    if MODULE == "hentaidatia" && mode == "popular" {
        let mut found = None;
        for block in doc.select(".lista")? {
            if field(&block,"h2")?.is_some_and(|v| v.contains("Populares")) { found = Some(block); break; }
        }
        let block = found.ok_or(BAD)?;
        let mut books = vec![];
        for card in block.select(".thumb-conteudo > a[href]")? {
            let path = href(&card)?;
            let art = select(&card,cover_rule)?;
            books.push(book(&path,&need(&card,title)?,art.as_deref())?);
        }
        return Ok(BookPage { books, has_next_page: false });
    }
    if MODULE == "exhentainetbr" && mode == "search" && filter_text(f,"letra").is_empty() { rows = ".post article.itemP"; }
    let mut nodes = doc.select(rows)?;
    if MODULE == "chaostrad" && mode == "latest" {
        nodes.sort_by_key(|v| std::cmp::Reverse(v.attr("data-date").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0)));
    }
    if MODULE == "omniscientscan" {
        let order = match mode { "popular" => "visits", "latest" => "recent", _ => filter_text(f,"_sort") };
        let metric = |v: &Node, key: &str| v.attr(key).and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
        match order {
            "az" | "za" => {
                nodes.sort_by_key(|v| v.attr("data-title").unwrap_or_default().to_lowercase());
                if order == "za" { nodes.reverse(); }
            }
            _ => nodes.sort_by_key(|v| std::cmp::Reverse((metric(v,match order {
                "visits" => "data-visits", "chapters" => "data-caps", _ => "data-ts",
            }),metric(v,"data-ts")))),
        }
        nodes.retain(|v| f.iter().all(|entry| match entry.id.as_str() {
            "_sort" => true,
            _ if entry.value.is_empty() => true,
            "genero" => v.attr("data-genres").is_some_and(|s| s.contains(&format!("|{}|",entry.value))),
            key => v.attr(&format!("data-{key}")).as_ref() == Some(&entry.value),
        }));
    }
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for node in nodes {
        if !shown(&node)? { continue; }
        let Some(href) = select(&node, link)? else { continue; };
        if MODULE == "eternalmangas" && field(&node,".em-series-type-badge")?.as_deref() == Some("Novela") { continue; }
        if MODULE == "mhscans" && field(&node,"div.comic-cover ~ span")?.is_some_and(|v| v.contains("Novel")) { continue; }
        if MODULE == "bryaoi" && node.text().contains("(Novel)") { continue; }
        let title = match select(&node,title)? {
            Some(name) => name,
            None if MODULE == "hentaifusion" => need(&node,"span.thumb-titulo")?,
            None if MODULE == "hentaicomics" => need(&node,"h2.link")?,
            None if MODULE == "fenixproject" => need(&node,"img@alt")?,
            None => continue,
        };
        if mode == "search" && !tpl.contains("{query}") && !matches!(MODULE,"montetai" | "hentaifusion") &&
            !title.to_lowercase().contains(&q.to_lowercase()) { continue; }
        let path = match route(&url,&href) {
            Err(_) if matches!(MODULE,"hentaidatia" | "hentaiyaoi" | "superhentai" | "superhq") => continue,
            result => result?,
        };
        if !path.starts_with(CONFIG.prefix) || !seen.insert(path.clone()) { continue; }
        validate(&path)?;
        let art = select(&node, cover_rule)?.and_then(|v| at(&url, &v).ok());
        books.push(book(&path, &title, art.as_deref())?);
    }
    let has_next_page = match MODULE {
        "hentaifusion" => doc.select("a")?.iter().any(|a| a.text().contains("Próxima página")),
        "blitztoons" => doc.select("nav.pager a")?.iter().any(|a| a.text().contains("Próxima")),
        "hentaicomics" if mode == "popular" => false,
        "mangatik" => doc.select("a.btn[href^='?page=']")?.iter().any(|a| a.text().contains("التالي")),
        "dassouscan" => doc.select("a.dsc-cat__pager-btn[href]")?.iter().any(|a| a.text().contains("Suivant")),
        _ if CONFIG.next.is_empty() => false,
        _ => doc.select_first(&CONFIG.next.replace("{next}", &(n+1).to_string()))?.is_some(),
    };
    Ok(BookPage { books, has_next_page })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let url = format!("{SITE}/{path}");
    let doc = page(&url)?;
    let [title, poster, description, author, status, genre] = CONFIG.info;
    if MODULE == "mangatik" {
        let data: Value = serde_json::from_str(&need(&doc, "script[type='application/ld+json']")?).map_err(|_| BAD)?;
        let status = terms(&doc, "span.badge")?.into_iter().find_map(|v| match v.as_str() {
            "مستمر" => Some("Ongoing".into()), "مكتمل" => Some("Completed".into()),
            "متوقف" => Some("Hiatus".into()), _ => None,
        });
        return Ok(BookDetails {
            key: url, title: scalar(&data["name"])?,
            author: string(&data["author"]["name"]).filter(|v| !matches!(v.to_lowercase().as_str(),"unknown"|"updating")),
            description: string(&data["description"]), status, genres: list(&data["genre"], ""),
            cover_url: cover(data["image"]["url"].as_str()),
        });
    }
    let art = select(&doc, poster)?.and_then(|s| at(&url, &s).ok());
    let state = select(&doc, status)?;
    let status = match state.as_deref() {
        Some("Em andamento") => Some("Ongoing".into()),
        Some("Concluída") => Some("Completed".into()),
        Some("Cancelada") => Some("Cancelled".into()),
        Some("Em pausa" | "Hiato") => Some("Hiatus".into()),
        _ => state,
    };
    Ok(BookDetails { key: url, title: need(&doc, title)?, author: select(&doc, author)?,
        cover_url: cover(art.as_deref()), description: select(&doc, description)?,
        genres: terms(&doc, genre)?, status })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let [row, link, name, date] = CONFIG.chapters;
    let mut url = format!("{SITE}/{path}");
    if n > 1 {
        if !matches!(MODULE,"montetai" | "mhscans") { return Err("source.removed".into()); }
        if MODULE == "montetai" { parameter(&mut url, "mt_chapter_page", &n.to_string()); }
    }
    if MODULE == "mhscans" { url = format!("{}/chapters?page={n}",url.trim_end_matches('/')); }
    let (doc, reference) = document_header(&url, if MODULE == "mhscans" { "x-pages" } else { "date" })?;
    let doc = public(doc)?;
    let mut chapters = Vec::new();
    let mut dates = Vec::new();
    let mut seen = BTreeSet::new();
    if MODULE == "eternalmangas" {
        let data: Value = serde_json::from_str(&need(&doc,"script#em-v2-payload")?).map_err(|_| BAD)?;
        for item in array(&data["content"]["chapters"])? {
            let relative = route(&url,required(&item["url"]["url"])?)?;
            chapters.push(chapter(path,&relative,required(&item["title"])?,None)?);
            dates.push(string(&item["published_at"]).unwrap_or_default());
        }
    } else if row.is_empty() {
        let title = match MODULE {
            "hentaicomics" | "hentaifusion" => "Oneshot",
            "brasilhentai" | "hentaidatia" | "hentaiyaoi" | "superhentai" => "Capítulo único",
            "zettahq" => "Capítulo Único",
            "superhq" => "Capítulo",
            "hentaiarchive" => "Chapter",
            _ => return Err(UNSUPPORTED.into()),
        };
        need(&doc, CONFIG.info[0])?;
        chapters.push(chapter(path, path, title, None)?);
        dates.push(select(&doc,date)?.unwrap_or_default());
    } else {
        for node in doc.select(row)? {
            if !shown(&node)? { continue; }
            if MODULE == "dassouscan" && node.select_first("a[href*='/inscription/'], .dsc-ch-hl__access--premium, a.is-locked")?.is_some() {
                continue;
            }
            let Some(href) = select(&node, link)? else { continue; };
            if href.starts_with('#') || href.starts_with("javascript:") { continue; }
            let mut id = route(&url, &href)?;
            if MODULE == "montetai" { id = id.replacen("obra/", "manga/", 1); }
            if !seen.insert(id.clone()) { continue; }
            let mut title = select(&node, name)?;
            let mut time = select(&node, date)?;
            let mut number = None;
            match MODULE {
                "mangatik" => {
                    let spans = terms(&node, "span")?;
                    let raw = node.attr("data-chapter").ok_or(BAD)?;
                    title = Some(spans.iter().find(|v| v.starts_with("الفصل")).cloned().unwrap_or_else(|| format!("الفصل {raw}")));
                    time = spans.last().cloned();
                    number = raw.parse().ok();
                }
                "chaostrad" => {
                    let value = id.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
                    number = value.parse().ok();
                    if title.is_none() { title = Some(format!("#{value}")); }
                }
                "mhscans" => number = node.attr("data-chapter-num").and_then(|v| v.parse().ok()),
                "omniscientscan" => number = node.attr("data-number").and_then(|v| v.parse().ok()),
                "mantrazscan" => {
                    let Some((_, suffix)) = id.rsplit_once("capitulo-") else { continue; };
                    let raw = suffix.split(|c: char| !c.is_ascii_digit() && c != '.').next().ok_or(BAD)?;
                    number = raw.parse().ok();
                    if number.is_none() { continue; }
                    title = Some(format!("Capítulo {raw}"));
                }
                "doujinhentai" => {
                    if title.is_none() { title = field(&node,"div.flex-1 a")?; }
                    if let Some(extra) = field(&node,"div.flex-1 div.text-sm.font-medium")?
                        && let Some(label) = title.as_mut() && *label != extra {
                        label.push_str(": ");
                        label.push_str(&extra);
                    }
                }
                "bryaoi" => number = node.attr("data-cap").and_then(|v| v.parse().ok()),
                "pointzerotoons" => number = node.attr("data-number").and_then(|v| v.parse().ok()),
                "dassouscan" if title.is_none() => title = select(&node,"a.dsc-manga-chapter-block__title-link")?,
                _ => {}
            }
            chapters.push(chapter(path, &id, &title.ok_or(BAD)?, number)?);
            dates.push(time.unwrap_or_default());
        }
    }
    if MODULE == "chaostrad" && chapters.is_empty() && doc.select_first("div.page-container[data-src]")?.is_some() {
        let value = path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
        chapters.push(chapter(path, path, &format!("#{value}"), value.parse().ok())?);
    }
    if chapters.is_empty() { return Err("source.unavailable".into()); }
    times(&mut chapters, &dates, if MODULE == "mhscans" { None } else { reference.as_deref() })?;
    if MODULE == "mantrazscan" { chapters.sort_by(|a,b| a.number.partial_cmp(&b.number).unwrap_or(std::cmp::Ordering::Equal)); }
    else if !CONFIG.ascending { chapters.reverse(); }
    let has_next_page = MODULE == "mhscans" && reference.and_then(|v| v.parse::<u32>().ok()).is_some_and(|total| n < total)
        || MODULE == "montetai" && field(&doc, "#mtv-chapters .mtv-pagination span")?
        .and_then(|v| v.split_whitespace().last()?.parse::<u32>().ok()).is_some_and(|pages| pages > n);
    Ok(ChapterPage { chapters, has_next_page })
}

pub fn images(_path: &str, id: &str) -> ResultOf<Images> {
    let id = if MODULE == "montetai" { id.replacen("manga/", "obra/", 1) } else { id.to_string() };
    let url = format!("{SITE}/{id}");
    if MODULE == "enchiladascan" {
        let mut pieces = id.trim_end_matches('/').rsplit('/');
        let chapter = clean(pieces.next().ok_or(BAD)?)?;
        let manga = clean(pieces.next().ok_or(BAD)?)?;
        let data = json(&format!("{SITE}/assets/mangas/{manga}/{chapter}/images.json"))?;
        return direct(array(&data)?.iter().map(scalar).collect::<ResultOf<_>>()?);
    }
    let doc = page(&url)?;
    if MODULE == "mantrazscan" {
        let mut urls = vec![];
        let mut seen = BTreeSet::new();
        let html = doc.outer_html();
        for rest in html.split("https://").skip(1) {
            let raw = rest.split(['"', '\\', ' ']).next().ok_or(BAD)?;
            if !raw.contains("/WP-manga/") { continue; }
            if !raw.rsplit_once('.').is_some_and(|(_,ext)| matches!(ext.to_ascii_lowercase().as_str(),"png"|"jpg"|"jpeg"|"webp")) { continue; }
            if seen.insert(raw) { urls.push(format!("https://{raw}")); }
        }
        return direct(urls);
    }
    if MODULE == "doujinhentai" {
        for script in doc.select("script")? {
            let data = script.text();
            let Some((_, tail)) = data.split_once("const pageUrls") else { continue; };
            let Some(start) = tail.trim().strip_prefix('=') else { continue; };
            let parsed = serde_json::Deserializer::from_str(start.trim()).into_iter::<Value>().next().ok_or(BAD)?.map_err(|_| BAD)?;
            let mut entries = vec![];
            for (n,link) in parsed.as_object().ok_or(BAD)? {
                entries.push((n.parse::<u32>().map_err(|_| BAD)?,at(&url,required(link)?)?));
            }
            entries.sort_by_key(|v| v.0);
            if !entries.is_empty() { return direct(entries.into_iter().map(|(_,link)|link).collect()); }
        }
        if doc.select_first(CONFIG.images[0])?.is_none() {
            return gallery(&doc,&url,"div.single-page-mode img.manga-image","src");
        }
    }
    if MODULE == "blitztoons" && doc.select_first(".pg-aviso")?.is_some() { return Err(DENIED.into()); }
    if MODULE == "superhq" {
        let entry = doc.select_first(".entry.single")?.ok_or(BAD)?;
        let mut urls = vec![];
        for node in entry.select("img")? {
            if let Some(raw) = select(&node,"@data-lazy-src|src")?.filter(|v| v.contains("/galerias/")) {
                let page = at(&url,&raw)?;
                if !urls.contains(&page) { urls.push(page); }
            }
        }
        if !urls.is_empty() { return direct(urls); }
        let href = need(&entry,"a[href*='/galerias/']@href")?;
        let next = format!("{SITE}/{}",route(&url,&href)?);
        return gallery(&page(&next)?,&next,"td img","src");
    }
    if MODULE == "hentaidatia" {
        let mut urls = vec![];
        for item in doc.select(CONFIG.images[0])? {
            let candidates = select(&item,"@data-srcset|srcset")?.unwrap_or_default();
            let original = candidates.split(',').filter_map(|v| {
                let mut words = v.split_whitespace();
                let link = words.next()?;
                Some((words.next()?.trim_end_matches('w').parse::<u32>().ok()?,link))
            }).max_by_key(|v| v.0).map(|v| v.1.to_owned());
            let raw = original.or(select(&item,"@data-src|src")?).ok_or(BAD)?;
            urls.push(at(&url,&raw)?);
        }
        return direct(urls);
    }
    gallery(&doc, &url, CONFIG.images[0], CONFIG.images[1])
}
