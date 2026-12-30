// Keiyoushi Madara.kt and MadaraNoAjax.kt, Apache-2.0.
use super::*;

const ORDER: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Relevance", ""),
        ("Latest", "latest"),
        ("A-Z", "alphabet"),
        ("Rating", "rating"),
        ("Trending", "trending"),
        ("Views", "views"),
        ("New", "new-manga"),
    ],
};
const AQUA: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Rating", "views"),
        ("Latest", "latest"),
        ("New", "new-manga"),
        ("A-Z", "alphabet"),
    ],
};
fn order(route: &str) -> Select<'static> {
    let options: &'static [(&'static str, &'static str)] = match route {
        "aquamanga" => return AQUA,
        "kensscan" => &[
            ("Relevance", ""),
            ("Latest", "latest"),
            ("A-Z", "alphabet"),
            ("Trending", "trending"),
            ("Most views", "views"),
            ("New", "new-manga"),
            ("Bookmarks", "bookmarks"),
        ],
        "bakamh" => &[
            ("相关性", ""),
            ("最近更新", "latest"),
            ("评分", "rating"),
            ("浏览最多", "views"),
            ("新上架", "new-manga"),
        ],
        "lgbtics" => &[
            ("Latest", "latest"),
            ("Relevance", ""),
            ("A-Z", "alphabet"),
            ("Rating", "rating"),
            ("Trending", "trending"),
            ("Views", "views"),
        ],
        _ => return ORDER,
    };
    Select {
        id: "sort",
        label: "Sort by",
        options,
    }
}

fn states(route: &str) -> &'static [(&'static str, &'static str)] {
    match route {
        "zazamanga" => &[
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
            ("Cancelled", "drop"),
        ],
        "bakamh" => &[
            ("连载中", "on-going"),
            ("完结", "end"),
            ("停刊", "canceled"),
            ("休刊", "on-hold"),
            ("即将推出", "upcoming"),
        ],
        "hentaitecanet" => &[
            ("Em Lançamento", "on-going"),
            ("Completa", "end"),
            ("Cancelada", "canceled"),
            ("Hiatus", "on-hold"),
            ("A Caminho", "upcoming"),
        ],
        _ => STATES,
    }
}

const ADULT: Select<'static> = Select {
    id: "adult",
    label: "Adult content",
    options: &[("All", ""), ("Exclude", "0"), ("Only", "1")],
};
const STATES: &[(&str, &str)] = &[
    ("Completed", "end"),
    ("Ongoing", "on-going"),
    ("Cancelled", "canceled"),
    ("On hold", "on-hold"),
    ("Upcoming", "upcoming"),
];

pub fn filters(c: &Madara, s: &Site) -> Vec<FilterDef> {
    if c.route == "mangarama" {
        let mut fields = vec![
            other::UK_ORDER.definition(),
            input("genre", "Жанри (ID або @назва)"),
            input("exclude", "Виключити жанри (ID або @назва)"),
            input("type", "Тип (ID або @назва)"),
            input("status", "Статус (ID або @назва)"),
            input("translator", "Команда перекладу (ID або @назва)"),
            input("mcf_year_from", "Рік від"),
            input("mcf_year_to", "Рік до"),
        ];
        taxonomy::catalog_choices(
            &mut fields,
            &[
                ("genre", "Жанр"),
                ("exclude", "Виключити жанр"),
                ("type", "Тип"),
                ("status", "Статус"),
                ("translator", "Команда перекладу"),
            ],
        );
        return fields;
    }
    if matches!(c.route, "noindexscan" | "goodtoon") {
        let mut fields = if c.route == "noindexscan" {
            other::portuguese_filters()
        } else {
            vec![input("genre", "Genre slug or @name")]
        };
        taxonomy::choices(&mut fields);
        return fields;
    }
    if c.route == "frierenonline" {
        return vec![];
    }
    let label = match c.route {
        "allporncomic" => "Genre name or ID",
        "lgbtics" | "kensscan" | "hentaitecanet" | "bakamh" | "zazamanga" => {
            "Genre slugs or @names, comma separated"
        }
        _ if c.html => "Genre slug or @name",
        _ => "Genre slugs or @names, comma separated",
    };
    let mut fields = vec![order(c.route).definition(), input("genre", label)];
    if c.route == "nhentaiyaoi" {
        fields.push(input(
            "language",
            "Language name or slug (overrides genre in text searches)",
        ));
    }
    if !c.html
        || matches!(
            c.route,
            "hentaitecanet" | "kensscan" | "bakamh" | "zazamanga" | "lgbtics"
        )
    {
        let author = if c.route == "lgbtics" {
            "Characters"
        } else {
            "Author"
        };
        fields.extend([
            input("author", author),
            input("artist", "Artist"),
            input("release", "Year"),
        ]);
        for &(label, id) in states(c.route)
            .iter()
            .chain([("Match every genre", "all_genres")].iter())
        {
            fields.push(FilterDef::Toggle {
                id: id.into(),
                label: label.into(),
                default: false,
            });
        }
        if s.nsfw && !matches!(c.route, "hentaitecanet" | "lgbtics" | "kensscan" | "bakamh") {
            fields.push(ADULT.definition());
        }
        if c.route == "lgbtics" {
            fields.push(input("parody", "Parody slug or @name"));
        }
        if c.route == "bakamh" {
            fields.push(input("tags", "Tags, comma separated"));
            fields.push(FilterDef::Toggle {
                id: "any_tag".into(),
                label: "Match any tag".into(),
                default: false,
            });
        }
        fields.retain(|v| match v {
            FilterDef::Text { id, .. } if c.route == "kensscan" => id != "author",
            FilterDef::Text { id, .. } if c.route == "bakamh" => id != "artist" && id != "release",
            FilterDef::Text { id, .. } if c.route == "lgbtics" => id != "release",
            FilterDef::Toggle { id, .. } if c.route == "lgbtics" => id != "all_genres",
            _ => true,
        });
    }
    if !taxonomy::supported(s) {
        fields.retain(|f| !matches!(f, FilterDef::Text { id, .. } | FilterDef::Toggle { id, .. } if id == "genre" || id == "all_genres"));
    }
    if c.route != "allporncomic" {
        taxonomy::choices(&mut fields);
    }
    fields
}

fn sort(b: &mut Form, key: &str) {
    b.add("vars[orderby]", "meta_value_num");
    b.add("vars[meta_key]", key);
    b.add("vars[order]", "DESC");
}

fn add_filters(b: &mut Form, f: &[FilterValue]) -> ResultOf<()> {
    let mut index = 0;
    for name in ["author", "artist", "release"] {
        let value = field(f, name);
        if !value.is_empty() {
            let prefix = format!("vars[tax_query][{index}]");
            b.add(&format!("{prefix}[taxonomy]"), &format!("wp-manga-{name}"));
            b.add(&format!("{prefix}[field]"), "name");
            b.add(&format!("{prefix}[terms]"), value);
            index += 1;
        }
    }
    let states = STATES.iter().filter(|(_, id)| field(f, id) == "true");
    for (i, (_, id)) in states.enumerate() {
        if i == 0 {
            b.add("vars[meta_query][status][key]", "_wp_manga_status");
            b.add("vars[meta_query][status][compare]", "IN");
        }
        b.add(&format!("vars[meta_query][status][value][{i}]"), id);
    }
    match ORDER.selected(f)?.unwrap_or("") {
        "latest" => sort(b, "_latest_update"),
        "trending" => sort(b, "_wp_manga_week_views_value"),
        "views" => sort(b, "_wp_manga_views"),
        "alphabet" => {
            b.add("vars[orderby]", "post_title");
            b.add("vars[order]", "ASC");
        }
        "new-manga" => {
            b.add("vars[orderby]", "date");
            b.add("vars[order]", "DESC");
        }
        "rating" => {
            for (key, meta) in [
                ("query_average_reviews", "_manga_avarage_reviews"),
                ("query_total_reviews", "_manga_total_votes"),
            ] {
                b.add(&format!("vars[meta_query][{key}][key]"), meta);
                b.add(&format!("vars[meta_query][{key}][compare]"), "EXISTS");
            }
            b.add("vars[orderby][query_average_reviews]", "DESC");
            b.add("vars[orderby][query_total_reviews]", "DESC");
        }
        _ => {}
    }
    match ADULT.selected(f)? {
        Some("0") => {
            b.add("vars[meta_query][adult][relation]", "OR");
            b.add("vars[meta_query][adult][0][key]", "manga_adult_content");
            b.add("vars[meta_query][adult][0][compare]", "NOT EXISTS");
            b.add("vars[meta_query][adult][1][key]", "manga_adult_content");
            b.add("vars[meta_query][adult][1][value]", "yes");
            b.add("vars[meta_query][adult][1][compare]", "NOT LIKE");
        }
        Some("1") => {
            b.add("vars[meta_query][adult][key]", "manga_adult_content");
            b.add("vars[meta_query][adult][value]", "yes");
            b.add("vars[meta_query][adult][compare]", "LIKE");
        }
        _ => {}
    }
    let genres = field(f, "genre");
    if !genres.is_empty() {
        let prefix = format!("vars[tax_query][{index}]");
        if field(f, "all_genres") == "true" {
            b.add(&format!("{prefix}[operator]"), "AND");
        }
        b.add(&format!("{prefix}[taxonomy]"), "wp-manga-genre");
        b.add(&format!("{prefix}[field]"), "slug");
        for (i, value) in genres.split(',').enumerate() {
            if i >= 24 {
                return Err(LIMIT.into());
            }
            b.add(&format!("{prefix}[terms][{i}]"), slug(value.trim())?);
        }
    }
    Ok(())
}

pub(super) fn ajax(
    c: &Madara,
    page: u32,
    listing: &str,
    q: &str,
    f: &[FilterValue],
    alt: bool,
) -> ResultOf<String> {
    let mut b = Form::default();
    b.add("action", "madara_load_more");
    b.add("page", &(page - 1).to_string());
    b.add("template", c.template);
    b.add("vars[paged]", "1");
    b.add("vars[template]", "archive");
    b.add("vars[posts_per_page]", &c.size.to_string());
    b.add("vars[post_type]", "wp-manga");
    b.add("vars[post_status]", "publish");
    b.add("vars[manga_archives_item_layout]", "big_thumbnail");
    if c.manga_only {
        b.add("vars[meta_query][0][key]", "_wp_manga_chapter_type");
        b.add("vars[meta_query][0][value]", "manga");
    }
    match listing {
        "popular" => sort(&mut b, "_wp_manga_views"),
        "latest" => sort(&mut b, "_latest_update"),
        _ => add_filters(&mut b, f)?,
    }
    if alt {
        b.add(
            "vars[meta_query][alternative][key]",
            "_wp_manga_alternative",
        );
        b.add("vars[meta_query][alternative][value]", q);
        b.add("vars[meta_query][alternative][compare]", "LIKE");
    } else if !q.is_empty() {
        b.add("vars[s]", q);
    }
    Ok(b.body())
}

fn archive_url(
    c: &Madara,
    s: &Site,
    listing: &str,
    page: u32,
    q: &str,
    f: &[FilterValue],
) -> ResultOf<String> {
    let aqua = c.route == "aquamanga";
    let order = match listing {
        "popular" => "views",
        "latest" => "latest",
        _ if aqua => AQUA.selected(f)?.unwrap_or("views"),
        _ => ORDER.selected(f)?.unwrap_or(""),
    };
    let genre = field(f, "genre");
    let search = !aqua && genre.is_empty() && (!q.is_empty() || c.route == "novelcrow");
    let home = listing == "popular" && c.route == "mangahub";
    let mut url = format!("{}/", s.base);
    let mut params = Form::default();
    if !home && !search {
        if !genre.is_empty() && c.route == "allporncomic" {
            if !valid_path(genre) {
                return Err(INVALID.into());
            }
            url.push_str(genre);
            url.push('/');
        } else if !genre.is_empty() && !aqua {
            url.push_str(&format!("{}/{}/", c.genre, slug(genre)?));
        } else if c.home_archive {
            let doc = s.get(&url)?;
            let href = attr(&doc, c.link, "href")?.ok_or(INVALID)?;
            let path = absolute(&url, &href)?;
            url.push_str(s.path(&path)?.split('/').next().ok_or(INVALID)?);
            url.push('/');
        } else {
            url.push_str(c.directory);
            url.push('/');
        }
    }
    if page > 1 {
        url.push_str(&format!("page/{page}/"));
    }
    if search {
        params.add(c.search_param, q);
        params.add("post_type", "wp-manga");
        if q.is_empty() && !order.is_empty() {
            params.add(c.order_param, order);
        }
    } else {
        if !order.is_empty() && !home {
            params.add(c.order_param, order);
        }
        if aqua && !genre.is_empty() {
            params.add("genre", slug(genre)?);
        }
        if !q.is_empty() {
            params.add(c.search_param, q);
        }
    }
    if c.route == "nhentaiyaoi" && !field(f, "language").is_empty() {
        params.add("wp-manga-author", slug(field(f, "language"))?);
    }
    Ok(params.url(&url))
}

// Amuy leaves the load-more button on the final page. WordPress may
// serialize the page size as a number or a quoted decimal.
fn amuy_page_size(script: &str) -> Option<u32> {
    let (_, field) = script.split_once("\"posts_per_page\"")?;
    let raw = field.trim_start().strip_prefix(':')?.trim_start();
    let (digits, tail) = if let Some(value) = raw.strip_prefix('"') {
        value.split_once('"')?
    } else {
        raw.split_at(raw.find(|c: char| !c.is_ascii_digit())?)
    };
    if !tail.trim_start().starts_with([',', '}']) || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&size| size > 0)
}

pub fn browse(
    c: &Madara,
    s: &Site,
    listing: &str,
    page: u32,
    q: &str,
    f: &[FilterValue],
) -> ResultOf<BookPage> {
    if !s.nsfw && !field(f, "adult").is_empty() {
        return Err(DENIED.into());
    }
    if s.single_series()
        && (s.provider() == "frierenonline"
            || f.iter().all(|v| v.value.is_empty() || v.value == "false"))
    {
        let mut books = vec![];
        if page == 1 {
            let item = c.details(s, &format!("{}/", s.base))?;
            if q.is_empty() || item.title.to_lowercase().contains(&q.to_lowercase()) {
                books.push(BookItem {
                    key: item.key,
                    title: item.title,
                    author: item.author,
                    cover_url: item.cover_url,
                });
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if let Some(page) = routes::linked(c, s, q, page)? {
        return Ok(page);
    }
    if c.route == "mangarama" {
        if page > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        return other::ukrainian(s, listing, q, f);
    }
    if !q.is_empty() && matches!(c.route, "manhwadashraw" | "ero18x") {
        return Err(UNSUPPORTED.into());
    }
    let normalized;
    let q = if c.route == "hentaicube" {
        normalized = q
            .replace('–', "-")
            .replace('’', "'")
            .replace(['“', '”'], "\"");
        normalized.as_str()
    } else {
        q
    };
    if c.route == "noindexscan" {
        return other::portuguese(c, s, listing, page, q, &taxonomy::resolve(c, s, q, f)?);
    }
    if (c.route == "cartoonporn" && listing == "popular")
        || (c.route == "dragontranslationorg" && listing == "latest")
    {
        return other::alternate_archive(c, s, page);
    }
    let resolved = taxonomy::resolve(c, s, q, f)?;
    let f = resolved.as_slice();
    if matches!(c.route, "goodtoon" | "zazamanga")
        || (listing.is_empty()
            && matches!(
                c.route,
                "hentaitecanet" | "kensscan" | "mangahot" | "lgbtics" | "bakamh"
            ))
        || (!q.is_empty() && matches!(c.route, "nhentaiyaoi" | "allporncomic" | "topmanhuafan"))
    {
        return custom(c, s, listing, page, q, f);
    }
    if c.html {
        // Manhwa-Latino redirects later text searches to page one. A
        // genre with a query still uses the paginated genre archive.
        let latino = s.id == "org.omnira.es.manhwalatino";
        let genre_archive = latino && !field(f, "genre").is_empty();
        if latino && !q.is_empty() && !genre_archive && page > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let url = archive_url(c, s, listing, page, q, f)?;
        let doc = match s.get(&url) {
            Err(e)
                if ((c.route == "lunascans" && !listing.is_empty())
                    || c.route == "nhentaiyaoi")
                    && e == "source.removed" =>
            {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            result => result?,
        };
        if page == 1 {
            taxonomy::learn(c, s, &doc, &url);
        }
        let mut books = cards(s, &doc, &url, c.rows, c.link, "img")?;
        if books.is_empty() && !q.is_empty() {
            books = cards(s, &doc, &url, c.search_rows, c.link, "img")?;
        }
        let has_next_page = if c.route == "lunascans" && !listing.is_empty() {
            books.len() >= 12
        } else if matches!(c.route, "amuy" | "bunmanga") {
            let heading = text(&doc, ".c-blog__heading .h4")?.unwrap_or_default();
            let total = heading
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.'))
                .filter(char::is_ascii_digit)
                .collect::<String>()
                .parse::<u32>()
                .ok();
            let count = doc.select("script")?.iter().find_map(|v| {
                if s.id == "org.omnira.pt.amuy" {
                    return amuy_page_size(&v.outer_html());
                }
                v.outer_html()
                    .split_once("\"posts_per_page\":")?
                    .1
                    .trim_start()
                    .split(|c: char| !c.is_ascii_digit())
                    .next()?
                    .parse::<u32>()
                    .ok()
            });
            total
                .zip(count)
                .is_some_and(|(n, size)| size > 0 && page.saturating_mul(size) < n)
        } else {
            (q.is_empty() || c.search_paging || genre_archive)
                && doc.select_first(c.next)?.is_some()
        };
        return Ok(BookPage {
            books,
            has_next_page,
        });
    }
    let url = format!("{}/wp-admin/admin-ajax.php", s.base);
    let mut books = vec![];
    let mut has_next_page = false;
    let mut seen = std::collections::BTreeSet::new();
    for alt in [false, true] {
        if alt && q.is_empty() {
            break;
        }
        let body = ajax(c, page, listing, q, f, alt)?;
        let response = s.request(post(&url, &body))?;
        let doc = document(&response.body)?;
        let rows = cards(s, &doc, &url, c.rows, c.link, "img")?;
        has_next_page |= rows.len() == c.size;
        for row in rows {
            if c.route == "hentai20ink"
                && s.language != "multi"
                && (s.language == "ko") != row.title.ends_with(" Raw")
            {
                continue;
            }
            if seen.insert(row.key.clone()) {
                books.push(row);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

// Provider-specific requests implemented by overrides of MadaraNoAjax or Madara.
fn custom(
    c: &Madara,
    s: &Site,
    listing: &str,
    page: u32,
    q: &str,
    f: &[FilterValue],
) -> ResultOf<BookPage> {
    let route = c.route;
    let mut params = Form::default();
    let mut url = format!("{}/", s.base);
    let genre = field(f, "genre");
    if route == "goodtoon" {
        if listing == "popular" {
            url.push_str("recommend/");
        } else if listing.is_empty() && q.is_empty() && !genre.is_empty() {
            url.push_str(&format!("{}/{}/", c.genre, slug(genre)?));
        } else if q.is_empty() {
            params.add("mcat", "all");
        }
        if page > 1 {
            params.add("pg", &page.to_string());
        }
        if !q.is_empty() {
            params.add("q", q);
        }
        let url = params.url(&url);
        let doc = s.get(&url)?;
        let mut books = Vec::new();
        if page == 1 {
            taxonomy::learn(c, s, &doc, &url);
        }
        for card in doc.select("a.card[href*='/manga/']")? {
            let Some(title) = text(&card, "div.subject")? else {
                continue;
            };
            let key = absolute(&url, &card.attr("href").ok_or(INVALID)?)?;
            s.path(&key)?;
            let cover_url = cover(s, &card, "div.thumb > img:not(.platform-icon)", &url)?;
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        let has_next_page = values(&doc, "div.pagination a.page-numbers")?
            .iter()
            .any(|v| v.contains("다음"));
        return Ok(BookPage {
            books,
            has_next_page,
        });
    }
    let sort = order(route)
        .selected(f)?
        .unwrap_or(if route == "lgbtics" { "latest" } else { "" });
    let parody = field(f, "parody");
    let statuses: Vec<_> = states(route)
        .iter()
        .filter(|(_, id)| field(f, id) == "true")
        .collect();
    let archive = route == "lgbtics"
        && (!parody.is_empty()
            || (q.is_empty()
                && genre.is_empty()
                && statuses.is_empty()
                && field(f, "author").is_empty()
                && field(f, "artist").is_empty()));
    if route == "zazamanga" && !listing.is_empty() {
        url.push_str(c.directory);
        params.add(
            c.order_param,
            if listing == "popular" {
                "views"
            } else {
                "latest"
            },
        );
    } else if archive {
        if !parody.is_empty() {
            url.push_str(&format!("comic-tag/{}/", slug(parody)?));
        } else {
            url.push_str("comic/");
        }
        if page > 1 {
            url.push_str(&format!("page/{page}/"));
        }
        if !sort.is_empty() || parody.is_empty() {
            params.add(c.order_param, if sort.is_empty() { "latest" } else { sort });
        }
    } else {
        if page > 1 && !matches!(route, "zazamanga" | "topmanhuafan") {
            url.push_str(&format!("page/{page}/"));
        }
        params.add(c.search_param, q);
        params.add("post_type", "wp-manga");
        if route != "topmanhuafan" {
            if !sort.is_empty() {
                params.add(
                    if route == "zazamanga" {
                        "orderby"
                    } else {
                        c.order_param
                    },
                    sort,
                );
            }
            if route == "nhentaiyaoi" {
                if !field(f, "language").is_empty() {
                    params.add("author", field(f, "language"));
                } else if !genre.is_empty() {
                    params.add("genre[]", slug(genre)?);
                }
            } else if route == "allporncomic" {
                let id = if genre.is_empty() {
                    field(f, "genre_id")
                } else {
                    genre
                };
                if !id.is_empty() {
                    if !id.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(INVALID.into());
                    }
                    params.add("asp_active", "1");
                    params.add("p_asid", "2");
                    params.add("p_asp_data", "1");
                    params.add("termset[wp-manga-genre][]", id);
                }
            } else {
                for (_, state) in statuses {
                    params.add("status[]", state);
                }
                for g in genre.split(',').map(str::trim).filter(|g| !g.is_empty()) {
                    params.add("genre[]", slug(g)?);
                }
                if field(f, "all_genres") == "true"
                    && route != "lgbtics"
                    && (route != "mangahot" || !genre.is_empty())
                {
                    params.add("op", "1");
                } else if route == "bakamh" {
                    params.add("op", "");
                }
                if matches!(route, "zazamanga" | "mangahot")
                    && let Some(v) = ADULT.selected(f)?.filter(|v| !v.is_empty())
                {
                    params.add("adult", v);
                }
                for id in ["author", "artist", "release"] {
                    let v = field(f, id);
                    if !v.is_empty() || (route == "bakamh" && id == "author") {
                        params.add(id, v);
                    }
                }
                if route == "bakamh" {
                    let tags = field(f, "tags").replace('，', ",");
                    if !tags.is_empty() {
                        let tags = tags
                            .split(',')
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                            .collect::<Vec<_>>();
                        if tags.len() > 10 {
                            return Err(LIMIT.into());
                        }
                        params.add("tags", &tags.join(","));
                        params.add(
                            "tag_op",
                            if field(f, "any_tag") == "true" {
                                "or"
                            } else {
                                "and"
                            },
                        );
                    }
                }
            }
        }
    }
    if page > 1 && matches!(route, "topmanhuafan" | "zazamanga") {
        params.add("page", &page.to_string());
    }
    let url = params.url(&url);
    let doc = match s.get(&url) {
        Err(e) if route == "nhentaiyaoi" && e == "source.removed" => {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        result => result?,
    };
    if page == 1 {
        taxonomy::learn(c, s, &doc, &url);
    }
    let rows = if route == "topmanhuafan" {
        c.search_rows
    } else {
        c.rows
    };
    let books = cards(s, &doc, &url, rows, c.link, "img")?;
    if route == "topmanhuafan"
        && page > 1
        && let Some(head) = books.first()
    {
        // ABI calls are independent. Re-read only the head of the first page to detect a loop.
        let url = format!(
            "{}/?{}={}&post_type=wp-manga",
            s.base,
            c.search_param,
            encode(q)
        );
        let root = s.get(&url)?;
        if let Some(first) = root.select_first(rows)?
            && let Some(href) = attr(&first, c.link, "href")?
            && s.path(&s.series_link(&url, &href)?)? == s.path(&head.key)?
        {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
    }
    let books = if route == "topmanhuafan" {
        if books.len() > 32 {
            return Err(LIMIT.into());
        }
        let mut resolved = Vec::new();
        for card in books {
            match c.details(s, &card.key) {
                Ok(book) => resolved.push(BookItem {
                    key: book.key,
                    title: book.title,
                    author: book.author,
                    cover_url: book.cover_url.or(card.cover_url),
                }),
                Err(e) if e == "source.removed" => continue,
                Err(e) => return Err(e),
            }
        }
        resolved
    } else {
        books
    };
    let next = if route == "mangahot" {
        "a.nextpostslink"
    } else {
        c.next
    };
    let has_next_page = (!matches!(route, "zazamanga" | "topmanhuafan") || page < 100)
        && doc.select_first(next)?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

#[cfg(test)]
mod amuy_tests {
    use super::amuy_page_size;

    #[test]
    fn recognize_numeric_and_string_counts() {
        assert_eq!(amuy_page_size(r#"{"posts_per_page":25}"#), Some(25));
        assert_eq!(
            amuy_page_size(r#"{"posts_per_page" : "25", "page": 1}"#),
            Some(25)
        );
    }

    #[test]
    fn reject_invalid_counts() {
        for value in [
            "0",
            "-1",
            "12.5",
            "25px",
            "4294967296",
            r#""24x""#,
            r#""12"#,
        ] {
            assert_eq!(
                amuy_page_size(&format!(r#"{{"posts_per_page":{value}}}"#)),
                None
            );
        }
    }
}
