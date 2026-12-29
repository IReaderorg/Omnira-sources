//! On-demand filter rosters. ABI 1 filter definitions are synchronous.
//! Retain slug inputs and resolve @labels only during the catalog operation.
//! Derived from Keiyoushi MadaraBase.fetchFilterData and regional overrides.
use super::*;

pub(super) fn supported(s: &Site) -> bool {
    !matches!(s.provider(), "frierenonline" | "rosesquadscans" | "inmortalscan" | "mangasnosekai" | "covenscan")
}

type Entries = Vec<(String, String)>;

fn roster(c: &Madara, s: &Site, field: &str) -> ResultOf<Entries> {
    let provider = s.provider();
    let url = match (provider, field) {
        ("lgbtics", "parody") => format!("{}/all-parodies/", s.base),
        ("lgbtics", _) => format!("{}/all-genres2/", s.base),
        ("hentaicube", _) => format!("{}/the-loai-genres/", s.base),
        ("goodtoon" | "fleurblanche", _) => s.base.into(),
        ("gedecomix" | "kensscan" | "novelcrow" | "zazamanga" | "bakamh" | "yaoifanclub" | "hentaitecanet", _) =>
            format!("{}/?{}=&post_type=wp-manga", s.base, c.search_param),
        _ => format!("{}/{}/", s.base, c.directory),
    };
    let doc = s.get(&url)?;
    let mut list = Entries::new();
    match provider {
        "noindexscan" => {
            for parent in doc.select("*:has(> input[name='genero[]'])")? {
                if let Some(value) = attr(&parent, "input[name='genero[]']", "value")? {
                    list.push((parent.text(), value));
                }
            }
        }
        "goodtoon" => {
            for button in doc.select("button.genre[data-genre]")? {
                if let Some(value) = button.attr("data-genre") { list.push((button.text(), value)); }
            }
        }
        "aquamanga" => {
            for pill in doc.select("div.aqua-genre-pills a.aqua-filter-pill")? {
                if let Some(href) = pill.attr("href") && let Some((_, code)) = href.split_once("genre=") {
                    list.push((pill.text(), code.into()));
                }
            }
        }
        "gedecomix" | "novelcrow" | "hentaitecanet" => {
            let selector = match provider {
                "gedecomix" => "#mc-filter label:has(input[name='genre[]'])",
                "hentaitecanet" => "form.search-advanced-form *:has(> input[name='genre[]'])",
                _ => "*:has(> input[name='genre[]'])",
            };
            for row in doc.select(selector)? {
                let name = if provider == "gedecomix" { text(&row, ".mc-check__box")?.unwrap_or_default() } else { row.text() };
                if let Some(value) = attr(&row, "input[name='genre[]']", "value")? { list.push((name, value)); }
            }
        }
        "kensscan" | "zazamanga" | "bakamh" | "yaoifanclub" => {
            let selector = match provider {
                "zazamanga" => "form.search-advanced-form input[name='genre[]']",
                "bakamh" => "input[name='genre[]']",
                _ => "div.checkbox-group input[name='genre[]']",
            };
            let fields = doc.select(selector)?;
            let labels = doc.select(&format!("{selector} + *"))?;
            if fields.len() != labels.len() { return Err(INVALID.into()); }
            for (input, label) in fields.iter().zip(labels) {
                if let Some(v) = input.attr("value") { list.push((label.text(), v)); }
            }
        }
        _ => {
            let menu = match provider {
                "allporncomicsco" => "ul.second-menu",
                "arbxcomix" => ".main-menu",
                "manhuausunoriginal" => "#gchips",
                "dragontranslationorg" => "body",
                "taurusfansub" => ".manga-genres",
                "arthurscan" => ".genre-item",
                "inkapk" => ".ink-genre-bar",
                "sacguzellik" => ".mgcr-modern-archive__genre-cloud",
                "hongtrateam" | "quadaocute" => ".genres-content",
                _ => "div.genres",
            };
            let selector = match (provider, field) {
                ("lgbtics", "parody") => "a[href*='/comic-tag/']".into(),
                ("lgbtics", _) => "a[href*='/comic-genre/']".into(),
                ("nhentaiyaoi", "language") => ".second-menu a[href*='/manga-author/']".into(),
                ("hentaicube", _) => ".layout-list a.title".into(),
                _ => format!("{menu} a[href*='/{}/']", c.genre),
            };
            for anchor in doc.select(&selector)? {
                let Some(href) = anchor.attr("href") else { continue; };
                let Ok(link) = absolute(&url, &href) else { continue; };
                let Ok(path) = s.path(&link) else { continue; };
                let Some(code) = path.rsplit('/').next() else { continue; };
                let raw = if provider == "hentaicube" { anchor.attr("title").unwrap_or_default() } else { anchor.text() };
                let mut name = raw.trim();
                if matches!(provider, "mangahot" | "lgbtics") && let Some((label, count)) = name.rsplit_once(" (")
                    && count.trim_end_matches(')').bytes().all(|b| b.is_ascii_digit()) { name = label; }
                list.push((name.into(), code.into()));
            }
        }
    }
    if list.len() > 2048 { return Err(LIMIT.into()); }
    Ok(list)
}

fn allporncomic(s: &Site, input: &str, query: bool) -> ResultOf<String> {
    let url = format!("{}/wp-json/madara-child/v1/genres", s.base);
    let response = s.request(HostHttpRequest::get(&url))?;
    let json: serde_json::Value = serde_json::from_str(&response.body).map_err(|_| INVALID)?;
    let rows = json.as_array().ok_or(INVALID)?;
    if rows.len() > 4096 { return Err(LIMIT.into()); }
    for item in rows {
        let Some(id) = item[0].as_u64() else { continue; };
        let Some(label) = item[1].as_str() else { continue; };
        let Some(url) = item[3].as_str() else { continue; };
        let Ok(path) = s.path(url) else { continue; };
        if input == id.to_string() || label.to_lowercase() == input.trim_start_matches('@').to_lowercase()
            || path.rsplit('/').next() == Some(input) {
            return Ok(if query { id.to_string() } else { path.into() });
        }
    }
    Err(INVALID.into())
}

pub(super) fn resolve(c: &Madara, s: &Site, q: &str, fields: &[FilterValue]) -> ResultOf<Vec<FilterValue>> {
    if !supported(s) && !field(fields, "genre").is_empty() { return Err(UNSUPPORTED.into()); }
    let mut out = fields.to_vec();
    for entry in &mut out {
        let id = entry.id.as_str();
        let input = entry.value.trim();
        if input.is_empty() { continue; }
        if c.route == "allporncomic" && id == "genre" {
            entry.value = allporncomic(s, input, !q.is_empty())?;
            continue;
        }
        let language = id == "language" && c.route == "nhentaiyaoi";
        if !language && !(id == "genre" || (id == "exclude" && c.route == "noindexscan") || (id == "parody" && c.route == "lgbtics")) { continue; }
        if !language && !input.split(',').any(|v| v.trim().starts_with('@')) { continue; }
        if id == "genre" && ((!q.is_empty() && c.route == "goodtoon")
            || (!q.is_empty() && c.route == "nhentaiyaoi" && !field(fields, "language").is_empty())
            || (c.route == "lgbtics" && !field(fields, "parody").is_empty())) { continue; }
        let list = roster(c, s, id)?;
        let mut values = Vec::new();
        for token in input.split(',').map(str::trim) {
            if values.len() >= 24 { return Err(LIMIT.into()); }
            if !language && !token.starts_with('@') { values.push(slug(token)?.to_owned()); continue; }
            let label = token.trim_start_matches('@').to_lowercase();
            let (name, code) = list.iter().find(|(name, code)| name.trim().to_lowercase() == label
                || (language && code == token)).ok_or(INVALID)?;
            if language && !q.is_empty() { values.push(name.trim().to_owned()); }
            else { values.push(slug(code)?.to_owned()); }
        }
        entry.value = values.join(",");
    }
    Ok(out)
}
