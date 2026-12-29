// Keiyoushi Madara.kt and MadaraNoAjax.kt, Apache-2.0.
use super::*;

const ORDER: Select<'static> = Select {
    id: "sort", label: "Sort by", options: &[
        ("Relevance", ""), ("Latest", "latest"), ("A-Z", "alphabet"),
        ("Rating", "rating"), ("Trending", "trending"), ("Views", "views"), ("New", "new-manga"),
    ],
};
const AQUA: Select<'static> = Select {
    id: "sort", label: "Sort by", options: &[
        ("Rating", "views"), ("Latest", "latest"), ("New", "new-manga"), ("A-Z", "alphabet"),
    ],
};
const ADULT: Select<'static> = Select {
    id: "adult", label: "Adult content", options: &[("All", ""), ("Exclude", "0"), ("Only", "1")],
};
const STATES: &[(&str, &str)] = &[
    ("Completed", "end"), ("Ongoing", "on-going"), ("Cancelled", "canceled"),
    ("On hold", "on-hold"), ("Upcoming", "upcoming"),
];

pub fn filters(c: &Madara, s: &Site) -> Vec<FilterDef> {
    let order = if c.route == "aquamanga" { AQUA } else { ORDER };
    let mut fields = vec![order.definition(), input("genre", if c.html { "Genre slug" } else { "Genre slugs, comma separated" })];
    if !c.html {
        fields.extend([input("author", "Author"), input("artist", "Artist"), input("release", "Year")]);
        for &(label, id) in STATES.iter().chain([("Match every genre", "all_genres")].iter()) {
            fields.push(FilterDef::Toggle { id: id.into(), label: label.into(), default: false });
        }
        if s.nsfw { fields.push(ADULT.definition()); }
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
        "alphabet" => { b.add("vars[orderby]", "post_title"); b.add("vars[order]", "ASC"); }
        "new-manga" => { b.add("vars[orderby]", "date"); b.add("vars[order]", "DESC"); }
        "rating" => {
            for (key, meta) in [("query_average_reviews", "_manga_avarage_reviews"), ("query_total_reviews", "_manga_total_votes")] {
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
        if field(f, "all_genres") == "true" { b.add(&format!("{prefix}[operator]"), "AND"); }
        b.add(&format!("{prefix}[taxonomy]"), "wp-manga-genre");
        b.add(&format!("{prefix}[field]"), "slug");
        for (i, value) in genres.split(',').enumerate() {
            if i >= 24 { return Err(LIMIT.into()); }
            b.add(&format!("{prefix}[terms][{i}]"), slug(value.trim())?);
        }
    }
    Ok(())
}

pub(super) fn ajax(c: &Madara, page: u32, listing: &str, q: &str, f: &[FilterValue], alt: bool) -> ResultOf<String> {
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
        b.add("vars[meta_query][alternative][key]", "_wp_manga_alternative");
        b.add("vars[meta_query][alternative][value]", q);
        b.add("vars[meta_query][alternative][compare]", "LIKE");
    } else if !q.is_empty() { b.add("vars[s]", q); }
    Ok(b.body())
}

fn archive_url(c: &Madara, s: &Site, listing: &str, page: u32, q: &str, f: &[FilterValue]) -> ResultOf<String> {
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
        if !genre.is_empty() && !aqua {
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
    if page > 1 { url.push_str(&format!("page/{page}/")); }
    if search {
        params.add(c.search_param, q);
        params.add("post_type", "wp-manga");
        if q.is_empty() && !order.is_empty() { params.add(c.order_param, order); }
    } else {
        if !order.is_empty() && !home { params.add(c.order_param, order); }
        if aqua && !genre.is_empty() { params.add("genre", slug(genre)?); }
        if !q.is_empty() { params.add(c.search_param, q); }
    }
    Ok(params.url(&url))
}

pub fn browse(c: &Madara, s: &Site, listing: &str, page: u32, q: &str, f: &[FilterValue]) -> ResultOf<BookPage> {
    if !s.nsfw && !field(f, "adult").is_empty() { return Err(DENIED.into()); }
    if c.html {
        let url = archive_url(c, s, listing, page, q, f)?;
        let doc = s.get(&url)?;
        let mut books = cards(s, &doc, &url, c.rows, c.link, "img")?;
        if books.is_empty() && !q.is_empty() {
            books = cards(s, &doc, &url, c.search_rows, c.link, "img")?;
        }
        let has_next_page = (q.is_empty() || c.search_paging) && doc.select_first(c.next)?.is_some();
        return Ok(BookPage { books, has_next_page });
    }
    let url = format!("{}/wp-admin/admin-ajax.php", s.base);
    let mut books = vec![];
    let mut has_next_page = false;
    let mut seen = std::collections::BTreeSet::new();
    for alt in [false, true] {
        if alt && q.is_empty() { break; }
        let body = ajax(c, page, listing, q, f, alt)?;
        let response = s.request(post(&url, &body))?;
        let doc = document(&response.body)?;
        let rows = cards(s, &doc, &url, c.rows, c.link, "img")?;
        has_next_page |= rows.len() == c.size;
        for row in rows {
            if c.route == "hentai20ink" && s.language != "multi" && (s.language == "ko") != row.title.ends_with(" Raw") {
                continue;
            }
            if seen.insert(row.key.clone()) { books.push(row); }
        }
    }
    Ok(BookPage { books, has_next_page })
}
