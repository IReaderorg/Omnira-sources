// Archive overrides from src/pt/noindexscan, src/all/nhentaiyaoi,
// src/es/dragontranslationorg and src/en/cartoonporn. Apache-2.0.
use super::*;

const PT: &[Select<'static>] = &[
    Select {
        id: "ordem",
        label: "Ordenar por",
        options: &[
            ("Atualizações", ""),
            ("Adicionadas recentemente", "newest"),
            ("Nome: A–Z", "alphabet"),
            ("Nota", "rating"),
        ],
    },
    Select {
        id: "tipo",
        label: "Tipo",
        options: &[
            ("Todos", ""),
            ("Manhwa", "Manhwa"),
            ("Pornhwa", "Pornhwa"),
            ("Doujin", "Doujin"),
            ("Doujinshi", "Doujinshi"),
        ],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[
            ("Todos", ""),
            ("Em andamento", "on-going"),
            ("Completa", "end"),
            ("Cancelada", "canceled"),
            ("Em espera", "on-hold"),
            ("Em breve", "upcoming"),
        ],
    },
    Select {
        id: "capitulos",
        label: "Quantidade de capítulos",
        options: &[
            ("Qualquer quantidade", ""),
            ("De 1 a 50", "short"),
            ("De 51 a 100", "medium"),
            ("Mais de 100", "long"),
        ],
    },
];

pub fn portuguese_filters() -> Vec<FilterDef> {
    let mut fields: Vec<_> = PT.iter().map(Select::definition).collect();
    fields.extend([
        input("ano", "Ano de lançamento"),
        input("genre", "Gêneros (slug ou @nome)"),
        input("exclude", "Excluir gêneros (slug ou @nome)"),
    ]);
    fields
}

pub fn portuguese(
    c: &Madara,
    s: &Site,
    listing: &str,
    page: u32,
    q: &str,
    f: &[FilterValue],
) -> ResultOf<BookPage> {
    let mut form = Form::default();
    if listing == "popular" {
        form.add("ordem", "rating");
    }
    if listing.is_empty() {
        for item in PT {
            if let Some(v) = item.selected(f)?.filter(|v| !v.is_empty()) {
                form.add(item.id, v);
            }
        }
        if !field(f, "ano").is_empty() {
            form.add("ano", field(f, "ano"));
        }
        for (id, key) in [("genre", "genero[]"), ("exclude", "sem-genero[]")] {
            for g in field(f, id)
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                form.add(key, slug(g)?);
            }
        }
        if !q.is_empty() {
            form.add("busca", q);
        }
    }
    if page > 1 {
        form.add("pagina", &page.to_string());
    }
    let url = form.url(&format!("{}/{}/", s.base, c.directory));
    let doc = s.get(&url)?;
    let mut books = vec![];
    if page == 1 {
        taxonomy::learn(c, s, &doc, &url);
    }
    for card in doc.select("li.mch-catalogue-card")? {
        if values(&card, ".mch-catalogue-card__meta span")?
            .iter()
            .any(|v| v.contains("Novel"))
        {
            continue;
        }
        let link = card.select_first(c.link)?.ok_or(INVALID)?;
        let key = absolute(&url, &link.attr("href").ok_or(INVALID)?)?;
        s.path(&key)?;
        books.push(BookItem {
            key,
            title: link.text(),
            author: None,
            cover_url: cover(s, &card, "img", &url)?,
        });
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(c.next)?.is_some(),
    })
}

pub fn alternate_archive(c: &Madara, s: &Site, page: u32) -> ResultOf<BookPage> {
    let segment = if page == 1 {
        String::new()
    } else {
        format!("page/{page}/")
    };
    let cartoon = c.route == "cartoonporn";
    let query = if cartoon {
        "m_orderby=views&m_order=desc"
    } else {
        "m_orderby=latest"
    };
    let url = format!("{}/{}/{segment}?{query}", s.base, c.directory);
    let doc = s.get(&url)?;
    let books = cards(s, &doc, &url, c.rows, c.link, "img")?;
    let next = if cartoon {
        format!("a[href*='/porncomic/page/{}/']", page + 1)
    } else {
        "a.nextpostslink".into()
    };
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(&next)?.is_some(),
    })
}

pub fn cartoon_index(s: &Site, key: &str, series: &Node) -> ResultOf<Vec<ChapterItem>> {
    let parent = format!("{}/", s.path(key)?);
    if !parent.starts_with("porncomic/") {
        return Err(DENIED.into());
    }
    let mut chapters = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for link in series.select("a[href*='/porncomic/']")? {
        let url = absolute(key, &link.attr("href").ok_or(INVALID)?)?;
        let Some(part) = s.path(&url)?.strip_prefix(&parent) else {
            continue;
        };
        if part.contains('/') || !seen.insert(part.to_string()) {
            continue;
        }
        let mut title = part.replace('-', " ");
        if let Some(first) = title.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        chapters.push(ChapterItem {
            key: format!("{}/{parent}{part}/", s.base),
            title,
            number: None,
            date_upload: None,
        });
    }
    if chapters.is_empty() {
        return Err(INVALID.into());
    }
    chapters.reverse();
    Ok(chapters)
}

pub fn dragon_index(
    c: &Madara,
    s: &Site,
    key: &str,
    info: Option<&mut EditionInfo>,
) -> ResultOf<Vec<ChapterItem>> {
    let response = s.request(HostHttpRequest::get(key))?;
    let doc = document(&response.body)?;
    if let Some(data) = info {
        data.series(c, s, &doc)?;
    }
    for script in doc.select("script[type='application/json']")? {
        let raw = script.text();
        if !raw.contains("mangaId") {
            continue;
        }
        let data: serde_json::Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
        let items = data["items"].as_array().ok_or(INVALID)?;
        if items.is_empty() || items.len() > 10000 {
            return Err(INVALID.into());
        }
        let mut chapters = vec![];
        let mut dates = Vec::new();
        for item in items.iter().rev() {
            dates.push(dates::chapter_date(
                s,
                item["ago"].as_str().unwrap_or_default().into(),
            ));
            let url = absolute(key, item["url"].as_str().ok_or(INVALID)?)?;
            s.path(&url)?;
            let title = item["name"]
                .as_str()
                .filter(|v| !v.is_empty())
                .ok_or(INVALID)?;
            chapters.push(ChapterItem {
                key: url,
                title: title.into(),
                number: None,
                date_upload: None,
            });
        }
        dates::assign(
            s,
            &mut chapters,
            &dates,
            dates::reference(&response).as_deref(),
        )?;
        return Ok(chapters);
    }
    Err(INVALID.into())
}

pub fn oneshot(doc: &Node, key: &str) -> ResultOf<Vec<String>> {
    let script = doc.select_first("#h4f-r2-data")?.ok_or(INVALID)?;
    let json: serde_json::Value = serde_json::from_str(&script.text()).map_err(|_| INVALID)?;
    let pages = json["images"].as_array().ok_or(INVALID)?;
    if pages.is_empty() || pages.len() > 1024 {
        return Err(INVALID.into());
    }
    pages
        .iter()
        .map(|v| absolute(key, v["src"].as_str().ok_or(INVALID)?))
        .collect()
}

pub const UK_ORDER: Select<'static> = Select {
    id: "sort",
    label: "Порядок",
    options: &[
        ("Популярні", "popular"),
        ("Оновлені", "updated"),
        ("Нові", "new"),
        ("Найстарші", "old"),
        ("За кількістю розділів", "chapters"),
    ],
};

type UkrainianMenus = std::collections::BTreeMap<&'static str, Vec<(String, String)>>;

fn ukrainian_menus(doc: &Node) -> ResultOf<UkrainianMenus> {
    let mut menus = UkrainianMenus::new();
    for node in doc
        .select(".mcf-genre-scroll .mcf-genre-item")?
        .into_iter()
        .take(512)
    {
        if let (Some(name), Some(code)) = (text(&node, "span")?, attr(&node, "input", "value")?) {
            menus.entry("genre").or_default().push((name, code));
        }
    }
    for item in doc.select(".mcf-team-select option")?.into_iter().take(512) {
        if let Some(id) = item.attr("value").filter(|s| !s.is_empty()) {
            menus
                .entry("translator")
                .or_default()
                .push((item.text().trim().into(), id));
        }
    }
    for section in doc.select(".mcf-section")?.into_iter().take(32) {
        let headings = section.text();
        let field = if headings.contains("Тип") {
            "type"
        } else if headings.contains("Статус") {
            "status"
        } else {
            continue;
        };
        for option in section.select(".mcf-check")?.into_iter().take(64) {
            if let (Some(name), Some(code)) =
                (text(&option, "span")?, attr(&option, "input", "value")?)
            {
                menus.entry(field).or_default().push((name, code));
            }
        }
    }
    for (id, entries) in &menus {
        taxonomy::remember(id, entries);
    }
    Ok(menus)
}

fn ukrainian_value<'a>(menus: &'a UkrainianMenus, id: &str, raw: &'a str) -> ResultOf<&'a str> {
    let Some(name) = raw.strip_prefix('@') else {
        return slug(raw);
    };
    let key = if id == "exclude" { "genre" } else { id };
    let mut found = menus
        .get(key)
        .ok_or(INVALID)?
        .iter()
        .filter(|(label, _)| label.to_lowercase() == name.to_lowercase());
    let (_, code) = found.next().ok_or(INVALID)?;
    if found.any(|(_, candidate)| candidate != code) {
        return Err(INVALID.into());
    }
    slug(code)
}

pub fn ukrainian(s: &Site, listing: &str, q: &str, f: &[FilterValue]) -> ResultOf<BookPage> {
    let mut args = Form::default();
    args.add(
        "mcf_sort",
        match listing {
            "popular" => "popular",
            "latest" => "updated",
            _ => UK_ORDER.selected(f)?.unwrap_or("popular"),
        },
    );
    // The module is registered SAFE. Never expose its adult filter branch.
    args.add("mcf_age", "sfw");
    if listing.is_empty() {
        let merged = taxonomy::merge(f)?;
        let f = merged.as_slice();
        let mut menus = UkrainianMenus::new();
        let mut year = None;
        if f.iter()
            .any(|v| v.value.split(',').any(|s| s.trim().starts_with('@')))
            || !field(f, "mcf_year_from").is_empty()
            || !field(f, "mcf_year_to").is_empty()
        {
            let response = s.request(HostHttpRequest::get(format!(
                "{}/manga/?mcf_age=sfw",
                s.base
            )))?;
            year = dates::reference(&response)
                .and_then(|date| date.split_whitespace().nth(3)?.parse::<u32>().ok())
                .filter(|n| *n >= 2018);
            menus = ukrainian_menus(&document(&response.body)?)?;
        }
        let mut genres = std::collections::BTreeSet::new();
        for (id, param) in [
            ("genre", "mcf_genre[]"),
            ("exclude", "mcf_genre_exclude[]"),
            ("type", "mcf_type[]"),
            ("status", "mcf_status[]"),
        ] {
            let mut seen = std::collections::BTreeSet::new();
            for v in field(f, id)
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                let code = ukrainian_value(&menus, id, v)?;
                if !seen.insert(code) {
                    continue;
                }
                if id == "genre" {
                    genres.insert(code);
                }
                if id == "exclude" && genres.contains(code) {
                    return Err(INVALID.into());
                }
                if seen.len() > 24 {
                    return Err(LIMIT.into());
                }
                args.add(param, code);
            }
        }
        if !field(f, "translator").is_empty() {
            args.add(
                "translator",
                ukrainian_value(&menus, "translator", field(f, "translator"))?,
            );
        }
        for param in ["mcf_year_from", "mcf_year_to"] {
            let raw = field(f, param);
            if raw.is_empty() {
                continue;
            }
            let value = raw.parse::<u32>().map_err(|_| INVALID)?.max(2018);
            let value = year.map_or(value, |upper| value.min(upper));
            args.add(param, &value.to_string());
        }
        if !q.is_empty() {
            args.add("mcf_search", q);
        }
    }
    let url = args.url(&format!("{}/manga/", s.base));
    let doc = s.get(&url)?;
    ukrainian_menus(&doc)?;
    let books = cards(
        s,
        &doc,
        &url,
        Madara::default().rows,
        ".post-title a",
        "img",
    )?;
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn ukrainian_chapters(
    s: &Site,
    key: &str,
    layout: &ChapterRows<'_>,
    series: &Node,
) -> ResultOf<Vec<ChapterItem>> {
    let mut access = None;
    for script in series.select("script")? {
        let body = script.text();
        let Some((_, raw)) = body.split_once("ManhvaChapterListUI = ") else {
            continue;
        };
        let data: serde_json::Value =
            serde_json::from_str(raw.trim().trim_end_matches(';')).map_err(|_| INVALID)?;
        access = Some(data["chapterAccess"].as_object().ok_or(DENIED)?.clone());
        break;
    }
    let access = access.ok_or(DENIED)?;
    let mut form = Form::default();
    form.add(
        "manga-core",
        s.path(key)?.rsplit('/').next().ok_or(INVALID)?,
    );
    form.add("manga_ajax", "1");
    form.add("maction", "get_chapters");
    let url = format!("{}/ajax/chapters/", key.trim_end_matches('/'));
    let doc = document(&s.request(post(&url, &form.body()))?.body)?;
    let mut rows = layout.parse(s, &doc, key)?;
    rows.retain(|r| {
        let chapter = r.key.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        access.get(chapter).and_then(|v| v["locked"].as_bool()) == Some(false)
    });
    if rows.is_empty() {
        return Err(DENIED.into());
    }
    rows.reverse();
    Ok(rows)
}

// LittleTyrant's initial list and its load-more responses can overlap.
// Remember the complete ordered sequence, not just the last chapter. An
// empty batch can contain only locked rows and is not a terminal marker.
#[derive(Default)]
struct TyrantPages(std::collections::BTreeSet<Vec<String>>);

impl TyrantPages {
    fn repeated<'a>(&mut self, keys: impl Iterator<Item = &'a str>) -> bool {
        let page: Vec<_> = keys
            .map(|key| key.trim_end_matches('/').to_owned())
            .collect();
        !page.is_empty() && !self.0.insert(page)
    }
}

pub fn tyrant(
    s: &Site,
    key: &str,
    layout: &ChapterRows<'_>,
    id: fn(&Node) -> ResultOf<String>,
    doc: &Node,
) -> ResultOf<Vec<ChapterItem>> {
    let mut rows = layout.parse(s, doc, key)?;
    if let Some(offset) = attr(doc, "#btn-load-more-chapters", "data-offset")? {
        let mut pages = TyrantPages::default();
        let first = offset.parse::<u32>().map_err(|_| INVALID)?;
        let post_id = id(doc)?;
        let url = format!("{}/wp-admin/admin-ajax.php", s.base);
        for i in 0..32 {
            let offset = first.checked_add(i * 12).ok_or(LIMIT)?;
            let body = format!("action=load_more_chapters&manga_id={post_id}&offset={offset}");
            let response = s.request(post(&url, &body))?;
            let data: serde_json::Value =
                serde_json::from_str(&response.body).map_err(|_| INVALID)?;
            if data["success"].as_bool() == Some(false) {
                return Err(DENIED.into());
            }
            let html = data["data"]["html"].as_str().ok_or(INVALID)?;
            if html.trim().is_empty() {
                break;
            }
            let page = document(html)?;
            if page.select_first(layout.row)?.is_none() {
                return Err(INVALID.into());
            }
            let more = layout.parse_at(s, &page, key, dates::reference(&response).as_deref())?;
            if pages.repeated(more.iter().map(|row| row.key.as_str())) {
                break;
            }
            if i == 31 || rows.len() + more.len() > 10000 {
                return Err(LIMIT.into());
            }
            rows.extend(more);
        }
    }
    if rows.is_empty() {
        return Err(INVALID.into());
    }
    let mut seen = std::collections::BTreeSet::new();
    rows.retain(|row| seen.insert(row.key.trim_end_matches('/').to_owned()));
    rows.reverse();
    Ok(rows)
}

#[cfg(test)]
mod ukrainian_filter_cases {
    use super::*;
    #[test]
    fn team_and_type_labels_are_isolated() {
        let menus = UkrainianMenus::from([
            ("translator", vec![("Sky".to_owned(), "11".to_owned())]),
            ("type", vec![("Sky".to_owned(), "22".to_owned())]),
        ]);
        let translator = ukrainian_value(&menus, "translator", "@Sky")
            .expect("Sky resolves in the translator menu");
        let kind = ukrainian_value(&menus, "type", "@Sky")
            .expect("Sky resolves independently in the type menu");
        assert_eq!(translator, "11");
        assert_eq!(kind, "22");
        assert!(ukrainian_value(&menus, "genre", "@Sky").is_err());
    }
}

#[cfg(test)]
mod tyrant_page_tests {
    use super::TyrantPages;

    #[test]
    fn partial_and_locked_pages_are_not_repeats() {
        let mut pages = TyrantPages::default();
        assert!(!pages.repeated(["c", "a"].into_iter()));
        assert!(!pages.repeated(std::iter::empty()));
        assert!(!pages.repeated(std::iter::empty()));
        assert!(!pages.repeated(["b", "a"].into_iter()));
    }

    #[test]
    fn repeated_page_can_be_nonconsecutive() {
        let mut pages = TyrantPages::default();
        assert!(!pages.repeated(["c/", "b/"].into_iter()));
        assert!(!pages.repeated(["b", "a"].into_iter()));
        assert!(pages.repeated(["c", "b"].into_iter()));
    }
}
