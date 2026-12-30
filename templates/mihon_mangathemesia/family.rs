// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaThemesia, MangaThemesiaAlt and paid chapter helper.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/dated_html.rs");
include!("../mihon_mangathemesia/catalog_filters.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");

const IMG: &[&str] = &[
    "data-lm-orig-src",
    "data-lazy-src",
    "data-src",
    "data-cfsrc",
    "src",
];
const LOCKS: &str = "a[data-bs-target], a[data-coin], [data-athlc-amount], .locked-badge, span[data-mrh-locked], .text-gold, .wmcp-paywall-wrapper";
const STATUS: &[&str] = &["All", "ongoing", "completed", "hiatus", "dropped"];
const TYPES: &[&str] = &["All", "Manga", "Manhwa", "Manhua", "Comic"];
const ORDER: &[&str] = &[
    "Default",
    "title",
    "titlereverse",
    "update",
    "latest",
    "popular",
];

pub const RELATED: Option<Related> = Some(related);

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    if SLUG == "goonscans" {
        return vec![];
    }
    if SLUG == "mangacan" {
        return catalog_fields("genres", "Genre name", 1);
    }
    let mut defs = vec![
        choice(
            "status",
            "Status",
            if matches!(SLUG, "manhwadesu" | "arenascans") {
                &STATUS[..4]
            } else {
                STATUS
            },
        ),
        choice("type", "Type", TYPES),
        choice(
            "order",
            "Order",
            if SLUG == "comicasura" {
                &["Default", "name_desc", "latest", "rating"]
            } else {
                ORDER
            },
        ),
    ];
    defs.extend(catalog_fields("genres", "Include genre", 3));
    if !matches!(SLUG, "comicasura" | "athreascans") {
        defs.extend(catalog_fields("exclude", "Exclude genre", 3));
    }
    if SLUG == "athreascans" {
        defs[2] = choice(
            "order",
            "Order",
            &[
                "popular",
                "Default",
                "title",
                "titlereverse",
                "update",
                "latest",
            ],
        );
    }
    if SLUG == "mihentai" {
        defs[0] = choice(
            "status",
            "Status",
            &["All", "publishing", "finished", "drop"],
        );
        defs[1] = choice(
            "type",
            "Type",
            &[
                "Default", "Manga", "Manhwa", "Manhua", "webtoon", "One-Shot", "doujin",
            ],
        );
    }
    if SLUG == "summertoon" {
        defs[0] = choice(
            "status",
            "Status",
            &["All", "current", "completed", "season_final", "dropped"],
        );
        defs[1] = choice("type", "Type", &["All", "manga", "manhwa", "manhua"]);
        defs[2] = choice(
            "order",
            "Order",
            &[
                "Default",
                "title",
                "titlereverse",
                "update",
                "added",
                "popular",
            ],
        );
    }
    if SLUG == "miauscan" {
        defs.insert(0, choice("language", "Language", &["es", "pt-BR"]));
    }
    if !matches!(
        SLUG,
        "rokaricomics" | "comicasura" | "athreascans" | "mihentai"
    ) {
        defs.extend([input("author", "Author"), input("yearx", "Year")]);
    }
    if !PROJECT.is_empty() {
        defs.push(FilterDef::Toggle {
            id: "project".into(),
            label: "Projects".into(),
            default: false,
        });
    }
    defs
}

fn categories(doc: &Node) -> Reply<Catalog> {
    let mut options = vec![];
    if SLUG == "mangacan" {
        for item in doc
            .select(".textwidget.custom-html-widget a")?
            .into_iter()
            .take(128)
        {
            if let Some(href) = item.attr("href")
                && let Ok(url) = link(&format!("{BASE}/"), &href)
                && let Ok(route) = path(&url)
            {
                options.push((item.text().trim().into(), route.into()));
            }
        }
        return Ok(options);
    }
    let selector = match SLUG {
        "comicasura" => ".filter-dropdown-container label",
        "arenascans" => "label",
        _ => "ul.genrez li",
    };
    for item in doc.select(selector)?.into_iter().take(256) {
        let input = match SLUG {
            "comicasura" => "input[type=checkbox][name*=genres]",
            "arenascans" => "input[name='genre[]']",
            _ => "input[type=checkbox]",
        };
        let Some(value) = item.select_first(input)?.and_then(|v| v.attr("value")) else {
            continue;
        };
        if value.is_empty() || (SLUG == "miauscan" && value == "307") {
            continue;
        }
        let name = match SLUG {
            "comicasura" => label(&item, "span")?,
            "arenascans" => Some(item.text().trim().into()),
            _ => label(&item, "label")?,
        };
        if let Some(name) = name {
            options.push((name, value));
        }
    }
    Ok(options)
}

fn selected(f: &[FilterValue]) -> Reply<Vec<String>> {
    let mut include = vec![];
    let mut exclude = selections(f, "exclude");
    for name in selections(f, "genres") {
        if let Some(skip) = name.strip_prefix('-') {
            exclude.push(skip.to_owned());
        } else {
            include.push(name);
        }
    }
    if include.is_empty() && exclude.is_empty() {
        return Ok(vec![]);
    }
    let dir = if SLUG == "lectorhentai" {
        "/tipo/all"
    } else {
        DIRECTORY
    };
    let options = categories(&document(&format!("{BASE}{dir}"))?)?;
    remember(&options);
    let mut ids = wire_values(&include, &options)?;
    if !exclude.is_empty() && matches!(SLUG, "comicasura" | "mangacan" | "athreascans") {
        return Err(UNSUPPORTED.into());
    }
    for value in wire_values(&exclude, &options)? {
        if ids.contains(&value) {
            return Err(INVALID.into());
        }
        ids.push(format!("-{value}"));
    }
    if SLUG == "mangacan" && ids.len() > 1 {
        return Err(INVALID.into());
    }
    Ok(ids)
}

fn url(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<String> {
    if SLUG == "goonscans" {
        let tail = if n > 1 {
            format!("page/{n}/")
        } else {
            String::new()
        };
        let order = if listing == "latest" {
            "latest_chapter"
        } else {
            "top_rated"
        };
        return Ok(format!("{BASE}/title/{tail}?orderby={order}"));
    }
    if !q.is_empty() {
        match SLUG {
            "athreascans" => {
                let term = q
                    .split(|c: char| c.is_whitespace() || matches!(c, '\'' | '’'))
                    .filter(|s| !s.is_empty())
                    .take(9)
                    .collect::<Vec<_>>()
                    .join(" ");
                return Ok(format!("{BASE}/page/{n}/?s={}", encode(&term)));
            }
            "bloomscans" => return Ok(format!("{BASE}/page/{n}/?s={}", encode(q))),
            "summertoon" => {
                let tail = if n > 1 {
                    format!("page/{n}/")
                } else {
                    String::new()
                };
                return Ok(format!("{BASE}/{tail}?s={}&post_type=wp-manga", encode(q)));
            }
            _ => (),
        }
    }
    let special = SLUG == "comicasura";
    let dir = if !PROJECT.is_empty() && field(f, "project") == "true" {
        PROJECT
    } else {
        DIRECTORY
    };
    let mut args = vec![];
    let mut base = format!("{BASE}{dir}/");
    if SLUG == "apkomik" && dir == PROJECT && !PROJECT.is_empty() {
        if n > 1 {
            base.push_str(&format!("page/{n}/"));
        }
        return Ok(base);
    }
    if SLUG == "mangacan" {
        return Ok(if q.is_empty() {
            format!("{BASE}/{}", selected(f)?.first().map_or("", String::as_str))
        } else {
            format!(
                "{BASE}/cari/{}/{n}.html",
                encode(
                    &q.split_whitespace()
                        .collect::<Vec<_>>()
                        .join("-")
                        .to_lowercase()
                )
            )
        });
    }
    if SLUG == "rokaricomics"
        && !q.is_empty()
        && f.iter()
            .all(|v| matches!(v.value.as_str(), "" | "-" | "All" | "Default" | "false"))
    {
        return Ok(format!("{BASE}/page/{n}/?s={}", encode(q)));
    }
    if SLUG == "sushiscan" && listing == "search" {
        base = format!("{BASE}/page/{n}/");
        args.push(format!("s={}", encode(q)));
    } else {
        if special {
            base = format!("{BASE}/advanced-search/");
        }
        if special || !q.is_empty() {
            args.push(format!(
                "{}={}",
                if special { "name" } else { "title" },
                encode(q)
            ));
        }
        args.push(format!("page={n}"));
    }
    if SLUG == "miauscan" && field(f, "language") == "pt-BR" {
        args.push("genre%5B%5D=307".into());
    }
    for key in ["author", "yearx", "status", "type", "order"] {
        let val = match (key, listing, special) {
            ("order", "popular", false) => "popular",
            ("order", "latest", false) => "update",
            ("order", "popular", true) => "rating",
            ("order", "latest", true) => "latest",
            ("order", "search", false) if SLUG == "athreascans" && field(f, key).is_empty() => {
                "popular"
            }
            _ => field(f, key),
        };
        if matches!(val, "" | "-" | "All" | "Default") {
            continue;
        }
        let param = if special && key == "order" {
            "sort"
        } else {
            key
        };
        let val = if (special || SLUG == "athreascans") && key == "type" {
            val.to_lowercase()
        } else {
            val.to_string()
        };
        args.push(format!("{param}={}", encode(&val)));
    }
    let genres = selected(f)?;
    if special && !genres.is_empty() {
        args.push(format!("genres={}", encode(&genres.join("_"))));
    } else {
        args.extend(genres.iter().map(|g| format!("genre%5B%5D={}", encode(g))));
    }
    Ok(format!("{base}?{}", args.join("&")))
}

fn auto_links() -> bool {
    DYNAMIC
        && omnira_source_sdk::host::settings::get("pref_auto_random_url").as_deref()
            != Some("false")
}

fn permanent(key: &str) -> String {
    if !DYNAMIC {
        return key.to_owned();
    }
    let slug = key
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let id = slug
        .split_once('-')
        .filter(|(p, _)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        .map_or(slug, |(_, s)| s);
    format!("{BASE}{DIRECTORY}/{id}/")
}

fn series(key: &str) -> Reply<(Node, Option<String>)> {
    if auto_links() {
        let target = permanent(key);
        let base = format!("{BASE}{DIRECTORY}/list-mode/");
        let mut current_match = None;
        let mut ambiguous = false;
        for a in document(&base)?.select("div#content div.soralist ul li a.series")? {
            let Some(href) = a.attr("href") else { continue };
            let Ok(current) = link(&base, &href) else {
                continue;
            };
            if current.trim_end_matches('/') == key.trim_end_matches('/') {
                return dated_document(&current);
            }
            if permanent(&current) == target {
                if current_match
                    .as_ref()
                    .is_some_and(|prior| prior != &current)
                {
                    ambiguous = true;
                }
                current_match = Some(current);
            }
        }
        if ambiguous {
            return Err("source.stale".into());
        }
        if let Some(current) = current_match {
            return dated_document(&current);
        }
    }
    dated_document(key)
}

fn clean_title(title: String) -> String {
    if SLUG == "miauscan"
        && let Some((prefix, name)) = title.strip_prefix('(').and_then(|s| s.split_once(')'))
        && matches!(
            prefix.trim().to_lowercase().as_str(),
            "português" | "portugues"
        )
    {
        return name.trim().to_owned();
    }
    title
}

fn live_search(q: &str) -> Reply<BookPage> {
    if q.chars().count() < 2 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let html = get(&format!("{BASE}/search/"))?;
    let script = html
        .split("<script")
        .find(|s| s.contains("glsa_live_search"))
        .ok_or(INVALID)?;
    let nonce = script
        .split_once("'nonce',")
        .and_then(|(_, s)| s.trim_start().strip_prefix('\''))
        .and_then(|s| s.split_once('\''))
        .map(|v| v.0)
        .ok_or(INVALID)?;
    if nonce.len() > 128 || nonce.is_empty() || !nonce.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(INVALID.into());
    }
    if q.contains(['\r', '\n']) {
        return Err(INVALID.into());
    }
    let mut form = String::new();
    for (name, val) in [
        ("action", "glsa_live_search"),
        ("term", q),
        ("nonce", nonce),
    ] {
        form.push_str(&format!(
            "--SearchForm\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n"
        ));
    }
    form.push_str("--SearchForm--\r\n");
    let mut req = HostHttpRequest::post(format!("{BASE}/wp-admin/admin-ajax.php"), form);
    req.headers.insert(
        "content-type".into(),
        "multipart/form-data; boundary=SearchForm".into(),
    );
    let data: serde_json::Value =
        serde_json::from_str(&response(http::request(&req)?)?).map_err(|_| INVALID)?;
    let doc = Node::parse(data["data"]["html"].as_str().ok_or(INVALID)?)?;
    let mut books = vec![];
    for a in doc.select("a.result-item")? {
        books.push(BookItem {
            key: link(BASE, &a.attr("href").ok_or(INVALID)?)?,
            title: first(&a, ".result-title")?.text(),
            author: None,
            cover_url: cover(BASE, a.select_first("img")?.and_then(|n| attr(&n, IMG))),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    if SLUG == "goonscans" && !q.is_empty() {
        return if n == 1 {
            live_search(q)
        } else {
            Ok(BookPage {
                books: vec![],
                has_next_page: false,
            })
        };
    }
    let mut url = url(listing, q, n, f)?;
    let mut doc = document(&url)?;
    if SLUG == "mangacan" && q.is_empty() {
        // Category pages can use different permalink schemes. Only use a
        // next link returned by the previous page of this selected category.
        if n > 8 {
            return Err(LIMIT.into());
        }
        let mut seen = std::collections::BTreeSet::from([url.clone()]);
        for number in 1..=n {
            let next = match doc.select_first("div.pagination .next, div.hpage .r")? {
                Some(node) => node
                    .attr("href")
                    .or(node.select_first("a[href]")?.and_then(|a| a.attr("href"))),
                None => None,
            };
            let target = next
                .map(|href| link(&url, &href))
                .transpose()?
                .filter(|v| seen.insert(v.clone()));
            if number == n {
                if number == 1
                    && let Ok(options) = categories(&doc)
                {
                    remember(&options);
                }
                return Ok(BookPage {
                    books: cards(&doc, &url)?,
                    has_next_page: n < 8 && target.is_some(),
                });
            }
            url = target.ok_or("source.removed")?;
            doc = document(&url)?;
        }
    }
    if n == 1
        && let Ok(options) = categories(&doc)
    {
        remember(&options);
    }
    let books = cards(&doc, &url)?;
    let next = if SLUG == "goonscans" {
        ".next-btn"
    } else if SLUG == "comicasura" {
        "a img[alt=Next]"
    } else {
        "div.pagination .next, div.hpage .r"
    };
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(next)?.is_some(),
    })
}

fn status_name(raw: String) -> String {
    const TRANSLATIONS: &[(&str, &[&str])] = &[
        (
            "Ongoing",
            &[
                "مستمرة",
                "en curso",
                "ongoing",
                "on going",
                "new season",
                "mass released",
                "ativo",
                "en cours",
                "en cours de publication",
                "đang tiến hành",
                "em lançamento",
                "онгоінг",
                "publishing",
                "devam ediyor",
                "em andamento",
                "in corso",
                "güncel",
                "berjalan",
                "продолжается",
                "updating",
                "lançando",
                "in arrivo",
                "emision",
                "en emision",
                "مستمر",
                "curso",
                "en marcha",
                "publicandose",
                "publicando",
                "连载中",
                "devam etmekte",
                "連載中",
            ],
        ),
        (
            "Completed",
            &[
                "completed",
                "completo",
                "complété",
                "fini",
                "achevé",
                "terminé",
                "tamamlandı",
                "đã hoàn thành",
                "hoàn thành",
                "مكتملة",
                "завершено",
                "finished",
                "finalizad",
                "completata",
                "one-shot",
                "bitti",
                "tamat",
                "completado",
                "concluído",
                "完結",
                "concluido",
                "已完结",
                "bitmiş",
            ],
        ),
        (
            "Cancelled",
            &[
                "canceled",
                "cancelled",
                "cancelado",
                "cancellato",
                "cancelados",
                "discontinued",
            ],
        ),
        ("Dropped", &["dropped", "abandonné"]),
        (
            "Hiatus",
            &[
                "hiatus",
                "on hold",
                "season end",
                "pausado",
                "en espera",
                "en pause",
                "en attente",
                "hiato",
            ],
        ),
    ];
    let value = raw.to_lowercase();
    if SLUG == "bloomscans" && value == "en emisión" {
        return "Ongoing".into();
    }
    if SLUG == "summertoon" && value == "sezon finali" {
        return "Hiatus".into();
    }
    for (label, terms) in TRANSLATIONS {
        if terms.iter().any(|term| value.contains(*term)) {
            return label.to_string();
        }
    }
    raw
}

fn fact(doc: &Node, names: &[&str]) -> Reply<Option<String>> {
    for row in doc.select(".infotable tr, .lrs-infotable tr, .imptdt, .fmed")? {
        let text = row.text().to_lowercase();
        if names.iter().any(|s| text.trim().starts_with(s)) {
            return label(&row, "td:last-child, i, b + span");
        }
    }
    Ok(None)
}

fn desu_fact(info: &Node, key: &str) -> Reply<Option<String>> {
    let mut selected = false;
    for node in info.select(".md-dl dt, .md-dl dd")? {
        if node.outer_html().starts_with("<dt") {
            selected = node.text().contains(key);
        } else if selected {
            return Ok(Some(node.text()));
        }
    }
    Ok(None)
}

fn alternative_titles(info: &Node) -> Reply<Option<String>> {
    let alternative = match SLUG {
        "goonscans" => info
            .select_first(".webtoon-alternate-names")?
            .and_then(|n| n.attr("data-full-text")),
        "manhwadesu" => Some(labels(info, ".md-chip-flat")?.join(", ")),
        "athreascans" => label(info, ".asv-alternative")?,
        _ => {
            let mut value = label(info, ".alternative, .alter, .seriestualt")?.or(fact(
                info,
                &["alternative", "alternatif", "الأسماء الثانوية"],
            )?);
            if value.is_none() {
                for field in info.select(".wd-full")? {
                    if field.text().to_lowercase().starts_with("alt") {
                        value = label(&field, "span")?;
                        if value.is_some() {
                            break;
                        }
                    }
                }
            }
            value
        }
    };
    Ok(alternative)
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let (doc, _) = series(key)?;
    let info = first(&doc, DETAILS)?;
    let title = first(&info, TITLE)?.text();
    let status = match SLUG {
        "goonscans" => label(&info, ".cover-status-badge")?,
        "miauscan" => label(&info, ".lm4-poster-status")?,
        "athreascans" => label(&info, ".asv-status")?,
        "lavascans" => label(&info, ".status-badge-lux")?,
        "manhwadesu" => label(&info, ".md-pill-st")?,
        _ => fact(
            &info,
            &[
                "status",
                "statut",
                "durum",
                "連載状況",
                "estado",
                "الحالة",
                "حالة العمل",
                "สถานะ",
                "stato",
                "statüsü",
            ],
        )?,
    };
    let author = if SLUG == "kombatch" {
        label(&info, ".imptdt-author-sub-2 .js-button-custom")?
    } else if SLUG == "goonscans" {
        label(&info, ".creators-list a[href*='/writer/']")?
    } else if SLUG == "manhwadesu" {
        label(&info, ".md-sh-by strong")?
    } else {
        fact(
            &info,
            &[
                "author",
                "auteur",
                "autor",
                "المؤلف",
                "mangaka",
                "seniman",
                "pengarang",
                "yazar",
                "ผู้แต่ง",
                "นักเขียน",
                "ผู้เขียน",
            ],
        )?
    };
    let artist = match SLUG {
        "goonscans" => label(&info, ".creators-list a[href*='/artist/']")?,
        "manhwadesu" => desu_fact(&info, "Artist")?,
        _ => fact(
            &info,
            &[
                "artist",
                "artiste",
                "artista",
                "الرسام",
                "الناشر",
                "i̇llüstratör",
                "çizer",
                "sanatçı",
                "นักวาด",
            ],
        )?,
    };
    let author = match (author, artist.filter(|s| s != "-" && s != "—")) {
        (Some(writer), Some(art)) if writer != art => Some(format!("{writer}, {art}")),
        (writer, art) => writer.or(art),
    };
    let mut genres = labels(&info, GENRES)?;
    let kind = match SLUG {
        "goonscans" => label(&info, ".webtoon-type a")?,
        "manhwadesu" => desu_fact(&info, "Tipe")?,
        _ => fact(&info, &["type", "ประเภท", "النوع", "tipe", "türü"])?
            .or(label(&info, "a[href*='type=']")?),
    };
    if let Some(kind) = kind.filter(|v| v != "-" && !genres.contains(v)) {
        genres.push(kind);
    }
    if SLUG == "athreascans"
        && let Some(kind) = label(&info, ".asv-type")?
        && !genres.contains(&kind)
    {
        genres.insert(0, kind);
    }
    if SLUG == "raindropfansub" {
        for field in info.select(".tsinfo .imptdt")? {
            if field.text().contains("Tür")
                && let Some(kind) = label(&field, "a")?
                && !genres.contains(&kind)
            {
                genres.insert(0, kind);
            }
        }
    }
    let mut description = label(&info, SUMMARY)?;
    if SLUG == "kombatch" {
        description = description.map(|s| {
            s.split("Download Batch")
                .next()
                .unwrap_or("")
                .trim()
                .to_owned()
        });
    }
    if SLUG == "miauscan" {
        genres.retain(|s| !s.contains("Português"));
        if description.is_none() {
            description = label(&doc, ".lm4-summary-short")?;
        }
    }
    let alternative = alternative_titles(&info)?;
    if let Some(names) = alternative.filter(|s| s.len() <= 2048) {
        let mut seen = std::collections::BTreeSet::new();
        let aliases = names
            .split(['|', '/', '•', ',', ';'])
            .map(str::trim)
            .filter(|&s| !s.is_empty() && s != "-" && s != title && seen.insert(s))
            .take(32)
            .collect::<Vec<_>>();
        if !aliases.is_empty() {
            let text = description.get_or_insert_with(String::new);
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(&aliases.join(" · "));
        }
    }
    Ok(BookDetails {
        key: key.into(),
        title: clean_title(title.trim_start_matches("Mangacanblog ").into()),
        author,
        status: status.map(status_name),
        genres,
        description,
        cover_url: cover(key, info.select_first(POSTER)?.and_then(|n| attr(&n, IMG))),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let (doc, reference) = series(key)?;
    let day_first = matches!(
        SLUG,
        "miauscan"
            | "komikdewasaart"
            | "komikmu"
            | "luvyaa"
            | "tsundokutraducoes"
            | "amangaplanet"
            | "noxsubs"
    );
    let mut out = vec![];
    let names = if let Some(info) = doc.select_first(DETAILS)? {
        let title = label(&info, TITLE)?
            .map(|name| clean_title(name.trim_start_matches("Mangacanblog ").into()));
        let alternate = alternative_titles(&info)?
            .filter(|s| s.len() <= 2048)
            .unwrap_or_default();
        series_names(
            title,
            alternate
                .split(['|', '/', '•', ',', ';'])
                .map(str::to_owned),
        )
    } else {
        None
    };
    let edition_language = if SLUG == "miauscan" {
        let marked = label(&doc, TITLE)?.is_some_and(|s| clean_title(s.clone()) != s);
        let genres = labels(&doc, ".mgen a")?;
        if marked || genres.iter().any(|s| s.contains("Português")) {
            Some("pt-BR")
        } else if genres.iter().any(|s| s.contains("Español")) {
            Some("es")
        } else {
            None
        }
    } else {
        None
    };
    for row in doc.select(CHAPTERS)? {
        if row.attr("data-athlc-amount").is_some()
            || row.attr("class").is_some_and(|c| {
                c.split_whitespace()
                    .any(|v| matches!(v, "locked" | "chapter-is-locked"))
            })
            || row.select_first(LOCKS)?.is_some()
            || (SLUG == "violetscans" && row.select_first("svg")?.is_some())
        {
            continue;
        }
        if SLUG == "ragescans" && row.select_first(".chbox .eph-num")?.is_none() {
            continue;
        }
        let Some(a) = row.select_first(if SLUG == "athreascans" {
            ".eph-num a[href]"
        } else {
            "a[href]"
        })?
        else {
            continue;
        };
        let Some(href) = a.attr("href") else { continue };
        let Ok(url) = link(key, &href) else { continue };
        if url.trim_end_matches('/') == key.trim_end_matches('/') {
            continue;
        }
        let mut name = label(&row, ".lch a, .chapternum, .ch-num, .chap-num, .text-sm.text-white, .lm4-chapter-name, .chapter-number")?.unwrap_or_else(||a.text());
        if SLUG == "miauscan"
            && let Some(subtitle) = label(&row, ".lm4-chapter-subtitle")?.filter(|s| s != &name)
        {
            name.push_str(" - ");
            name.push_str(&subtitle);
        }
        let mut item = chapter(url, name)?;
        item.series = names.clone();
        item.language = edition_language.map(str::to_owned);
        if let Some(date) = row
            .select_first(".chapterdate, .ch-date, .chap-date, .lm4-chapter-date, .chapter-date")?
        {
            item.date_upload = upload_date(
                &date.attr("datetime").unwrap_or_else(|| date.text()),
                reference.as_deref(),
                day_first,
            );
        }
        item.number = row
            .attr("data-num")
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite());
        out.push(item);
    }
    let newest_first = if SLUG == "raindropfansub" {
        let endpoint = doc
            .select_first("a:has(.epcurlast)")?
            .and_then(|a| a.attr("href"))
            .and_then(|s| link(key, &s).ok());
        endpoint.as_ref() == out.first().map(|c| &c.key)
    } else {
        !matches!(SLUG, "flashmanga" | "singmanga" | "noxsubs")
    };
    if newest_first {
        out.reverse();
    }
    if let Some(last) = out.last_mut()
        && last.date_upload.is_none()
    {
        let mut modified = doc.select_first(".listinfo time[itemprop=dateModified]")?;
        if modified.is_none() {
            for item in doc.select(".fmed, span")? {
                if item.text().to_lowercase().contains("update")
                    && let Some(time) = item.select_first("time")?
                {
                    modified = Some(time);
                    break;
                }
            }
        }
        last.date_upload = modified
            .and_then(|t| t.attr("datetime"))
            .and_then(|s| upload_date(&s, None, false));
    }
    Ok(out)
}

fn script_pages(body: &str) -> Reply<Vec<String>> {
    // Ads can also follow the reader in the same script. Limit the search to
    // the argument, skipping parentheses inside quoted URLs.
    let body = if let Some((_, args)) = body.split_once("ts_reader.run(") {
        let args = args
            .split_once("</script>")
            .map_or(args, |(source, _)| source);
        let mut quote = None;
        let mut escaped = false;
        let end = args
            .find(|c: char| {
                if escaped {
                    escaped = false;
                } else if let Some(delimiter) = quote {
                    if c == delimiter {
                        quote = None;
                    } else if c == '\\' {
                        escaped = true;
                    }
                } else if matches!(c, '"' | '\'') {
                    quote = Some(c);
                } else {
                    return c == ')';
                }
                false
            })
            .ok_or(INVALID)?;
        &args[..end]
    } else {
        body
    };
    let mut candidates = Vec::new();
    for key in ["images", "imageUrls"] {
        for (at, _) in body.match_indices(key).take(128) {
            if body[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '$')) {
                continue;
            }
            candidates.push((at, key));
        }
    }
    candidates.sort_unstable();
    for (at, key) in candidates {
        let tail = body[at + key.len()..]
            .trim_start_matches(['"', '\''])
            .trim_start();
        let Some(data) = tail.strip_prefix([':', '=']) else {
            continue;
        };
        if !data.trim_start().starts_with('[') {
            continue;
        }
        let list = serde_json::Deserializer::from_str(data)
            .into_iter::<Vec<String>>()
            .next()
            .ok_or(INVALID)?
            .map_err(|_| INVALID)?;
        if list.len() > 512 {
            return Err(LIMIT.into());
        }
        if list.is_empty() || list.iter().any(|url| url.trim().is_empty()) {
            return Err(INVALID.into());
        }
        return Ok(list);
    }
    Err(INVALID.into())
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let body = if SLUG == "bloomscans" {
        let mut req = HostHttpRequest::post(key, "");
        req.headers.insert(
            "content-type".into(),
            "application/x-www-form-urlencoded".into(),
        );
        response(http::request(&req)?)?
    } else {
        get(key)?
    };
    let doc = Node::parse(&body)?;
    if (SLUG == "hijala" && doc.select_first("#chapter-pages-js-before")?.is_some())
        || (SLUG == "mangakimi"
            && doc
                .select_first("#readerarea div.displayImage + script")?
                .is_some())
    {
        return Err(UNSUPPORTED.into());
    }
    if SLUG == "areamanga" {
        let id = first(&doc, "#comment_post_ID")?
            .attr("value")
            .ok_or(INVALID)?;
        if id.is_empty() || !id.bytes().all(|v| v.is_ascii_digit()) {
            return Err(INVALID.into());
        }
        let mut req = HostHttpRequest::post(
            format!("{BASE}/wp-admin/admin-ajax.php"),
            format!("action=get_secure_chapter_images&chapter_id={id}"),
        );
        req.headers.insert(
            "content-type".into(),
            "application/x-www-form-urlencoded".into(),
        );
        let json: serde_json::Value =
            serde_json::from_str(&response(http::request(&req)?)?).map_err(|_| INVALID)?;
        if json["success"] != true || json["data"]["status"] != "unlocked" {
            return Err(DENIED.into());
        }
        let content = json["data"]["content"].as_str().ok_or(INVALID)?;
        return images(&Node::parse(content)?, key, "img", IMG);
    }
    if SLUG == "lethescans" {
        let src = first(&doc, "script[data-src*='/litespeed/js/']")?
            .attr("data-src")
            .ok_or(INVALID)?;
        let script = get(&link(key, &src)?)?;
        return script_pages(&script)?
            .iter()
            .map(|s| absolute(key, s))
            .collect();
    }
    if doc
        .select_first("#readerarea .wmcp-paywall-wrapper")?
        .is_some()
    {
        return Err("source.subscription".into());
    }
    let mut urls = vec![];
    for node in doc.select(PAGES)? {
        // Empty lazy-load slots do not suppress the plain reader JSON.
        let Some(src) = attr(&node, IMG) else {
            continue;
        };
        if urls.len() >= 512 {
            return Err(LIMIT.into());
        }
        urls.push(absolute(key, &src)?);
    }
    if urls.is_empty() {
        let script =
            doc.select_first("script[src^='data:text/javascript;base64,dHNfcmVhZGVyLnJ1bih7']")?;
        let text = if let Some(data) = script.and_then(|s| s.attr("src")) {
            use base64::Engine;
            let (_, encoded) = data.split_once(',').ok_or(INVALID)?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| INVALID)?;
            String::from_utf8(bytes).map_err(|_| INVALID)?
        } else {
            body
        };
        urls = script_pages(&text)?
            .iter()
            .map(|s| absolute(key, s))
            .collect::<Reply<_>>()?;
    }
    if matches!(SLUG, "flashmanga" | "singmanga") {
        for url in &mut urls {
            if let Some(path) = url.strip_prefix("https://flash-manga.com/") {
                *url = format!("https://flash-manga.net/{path}");
            }
        }
    }
    if SLUG == "strayfansub"
        && urls
            == [format!(
                "{BASE}/wp-content/uploads/2026/04/WhatsApp-Image-2026-04-16-at-2.10.41-AM-2-266x150.jpeg"
            )]
    {
        return Err("source.unavailable".into());
    }
    Ok(urls)
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let directory = format!("{}/", DIRECTORY.trim_matches('/'));
    let direct_series = path(url)?
        .trim_end_matches('/')
        .strip_prefix(&directory)
        .is_some_and(|slug| !slug.is_empty() && !slug.contains('/'));
    let entry = if direct_series {
        url.to_owned()
    } else {
        let doc = document(url)?;
        let selector = match SLUG {
            "lethescans" => ".ts-breadcrumb a[href*='/manga/']",
            "manhwadesu" => "a.md-rhead-series",
            _ => ".allc a[href]",
        };
        if let Some(anchor) = doc.select_first(selector)? {
            link(url, &anchor.attr("href").ok_or(INVALID)?)?
        } else {
            first(&first(&doc, DETAILS)?, TITLE)?;
            url.to_owned()
        }
    };
    if auto_links() {
        details(&permanent(&entry))
    } else {
        details(&entry)
    }
}

fn related(key: &str) -> Reply<Vec<BookItem>> {
    let (doc, _) = series(key)?;
    cards(&doc, key)
}

fn cards(doc: &Node, url: &str) -> Reply<Vec<BookItem>> {
    let mut books = vec![];
    let mut originals = Vec::new();
    let auto = auto_links();
    for row in doc.select(CARDS)? {
        if matches!(SLUG, "violetscans" | "moondaisyscans" | "tsundokutraducoes")
            && row.select_first(".novelabel")?.is_some()
        {
            continue;
        }
        if SLUG == "lethescans" && row.select_first(".type.Novel")?.is_some() {
            continue;
        }
        let href = if SLUG == "comicasura" {
            row.attr("href")
        } else {
            row.select_first("a")?.and_then(|a| a.attr("href"))
        };
        let Some(href) = href else { continue };
        let Ok(key) = link(url, &href) else { continue };
        let img = row.select_first(if SLUG == "komikstation" {
            "img.ts-post-image"
        } else {
            "img"
        })?;
        let title = if SLUG == "goonscans" {
            img.as_ref().and_then(|i| i.attr("alt"))
        } else if SLUG == "comicasura" {
            img.as_ref().and_then(|i| i.attr("title"))
        } else {
            label(&row, ".bigor .tt, h3 a")?
                .or(row.select_first("a")?.and_then(|a| a.attr("title")))
        };
        if let Some(title) = title {
            let identifier = if auto { permanent(&key) } else { key.clone() };
            originals.push((key, title.clone()));
            books.push(BookItem {
                title: clean_title(title),
                key: identifier,
                author: None,
                cover_url: cover(url, img.and_then(|i| attr(&i, IMG))),
            });
        }
    }
    if auto || SLUG == "miauscan" {
        separate_editions(&mut books, &originals, auto);
    }
    Ok(books)
}

// A random prefix can coincide with a real numeric edition prefix. Keep the
// source path whenever normalization would merge two distinct cards.
fn separate_editions(books: &mut [BookItem], originals: &[(String, String)], auto: bool) {
    let mut routes = std::collections::BTreeMap::<String, std::collections::BTreeSet<&str>>::new();
    let mut titles = std::collections::BTreeMap::<String, std::collections::BTreeSet<&str>>::new();
    for (book, (route, title)) in books.iter().zip(originals) {
        if auto {
            routes.entry(book.key.clone()).or_default().insert(route);
        }
        if SLUG == "miauscan" {
            titles.entry(book.title.clone()).or_default().insert(title);
        }
    }
    for (book, (route, title)) in books.iter_mut().zip(originals) {
        if routes.get(&book.key).is_some_and(|set| set.len() > 1) {
            book.key.clone_from(route);
        }
        if titles.get(&book.title).is_some_and(|set| set.len() > 1) {
            book.title.clone_from(title);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portuguese_prefix_is_specific_to_miauscan() {
        for title in ["( Português ) Title", "(Portugues) Title"] {
            let expected = if SLUG == "miauscan" { "Title" } else { title };
            assert_eq!(clean_title(title.into()), expected);
        }
        for title in ["(Español) Title", "(Português Title", "Title (Português)"] {
            assert_eq!(clean_title(title.into()), title);
        }
    }

    #[test]
    fn colliding_permalinks_restore_original_edition_keys() {
        let originals = vec![
            ("manga/14-star/".into(), "Star".into()),
            ("manga/22-star/".into(), "Star".into()),
        ];
        let mut books: Vec<_> = (0..2)
            .map(|_| BookItem {
                key: "manga/star/".into(),
                title: "Star".into(),
                author: None,
                cover_url: None,
            })
            .collect();
        separate_editions(&mut books, &originals, true);
        assert_eq!(books[0].key, "manga/14-star/");
        assert_eq!(books[1].key, "manga/22-star/");
    }
    #[test]
    fn plain_reader_json_preserves_page_order() {
        let list = script_pages(r#"ts_reader.run({"sources":[{"images":["/10.png","/2.png"]}]});"#)
            .expect("plain list");
        assert_eq!(list, ["/10.png", "/2.png"]);
        assert!(script_pages("images: [dynamic()]").is_err());
        let source = r#"images: ["/ad.jpg"]; ts_reader.run({"imageUrls":["/b","/a"]});"#;
        let pages = script_pages(source).expect("reader payload after unrelated image list");
        assert_eq!(pages, ["/b", "/a"]);
        assert!(script_pages(r#"ts_reader.run({});images=["/ad.jpg"];"#).is_err());
        let quoted = r#"ts_reader.run({"images":["/p(1).png","/2.png"]});"#;
        assert_eq!(
            script_pages(quoted).expect("quoted URL"),
            ["/p(1).png", "/2.png"]
        );
        assert!(script_pages(r#"preloadimages: ["/unrelated.jpg"]"#).is_err());
    }
}
