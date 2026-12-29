//! On-demand filter rosters. ABI 1 filter definitions are synchronous.
//! Retain slug inputs and resolve @labels only during the catalog operation.
//! Derived from Keiyoushi MadaraBase.fetchFilterData and regional overrides.
use super::*;

pub(super) fn supported(s: &Site) -> bool {
    !matches!(
        s.provider(),
        "frierenonline" | "rosesquadscans" | "inmortalscan" | "mangasnosekai" | "covenscan"
    )
}

type Entries = Vec<(String, String)>;

fn roster(c: &Madara, s: &Site, field: &str) -> ResultOf<Entries> {
    let provider = s.provider();
    let url = match (provider, field) {
        ("lgbtics", "parody") => format!("{}/all-parodies/", s.base),
        ("lgbtics", _) => format!("{}/all-genres2/", s.base),
        ("hentaicube", _) => format!("{}/the-loai-genres/", s.base),
        ("goodtoon" | "fleurblanche", _) => s.base.into(),
        (
            "gedecomix" | "kensscan" | "novelcrow" | "zazamanga" | "bakamh" | "yaoifanclub"
            | "hentaitecanet",
            _,
        ) => format!("{}/?{}=&post_type=wp-manga", s.base, c.search_param),
        _ => format!("{}/{}/", s.base, c.directory),
    };
    let doc = s.get(&url)?;
    let list = extract(c, s, field, &url, &doc)?;
    remember(field, &list);
    Ok(list)
}

fn extract(c: &Madara, s: &Site, field: &str, url: &str, doc: &Node) -> ResultOf<Entries> {
    let provider = s.provider();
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
                if let Some(value) = button.attr("data-genre") {
                    list.push((button.text(), value));
                }
            }
        }
        "aquamanga" => {
            for pill in doc.select("div.aqua-genre-pills a.aqua-filter-pill")? {
                if let Some(href) = pill.attr("href")
                    && let Some((_, code)) = href.split_once("genre=")
                {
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
                let name = if provider == "gedecomix" {
                    text(&row, ".mc-check__box")?.unwrap_or_default()
                } else {
                    row.text()
                };
                if let Some(value) = attr(&row, "input[name='genre[]']", "value")? {
                    list.push((name, value));
                }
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
            if fields.len() != labels.len() {
                return Err(INVALID.into());
            }
            for (input, label) in fields.iter().zip(labels) {
                if let Some(v) = input.attr("value") {
                    list.push((label.text(), v));
                }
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
                let Some(href) = anchor.attr("href") else {
                    continue;
                };
                let Ok(link) = absolute(url, &href) else {
                    continue;
                };
                let Ok(path) = s.path(&link) else {
                    continue;
                };
                let Some(code) = path.rsplit('/').next() else {
                    continue;
                };
                let raw = if provider == "hentaicube" {
                    anchor.attr("title").unwrap_or_default()
                } else {
                    anchor.text()
                };
                let mut name = raw.trim();
                if matches!(provider, "mangahot" | "lgbtics")
                    && let Some((label, count)) = name.rsplit_once(" (")
                    && count
                        .trim_end_matches(')')
                        .bytes()
                        .all(|b| b.is_ascii_digit())
                {
                    name = label;
                }
                list.push((name.into(), code.into()));
            }
        }
    }
    if list.len() > 2048 {
        return Err(LIMIT.into());
    }
    Ok(list)
}

// Only public display names are cached. A selection is always resolved
// from the current provider menu. Offline schema calls do not do network IO.
fn facet(id: &str) -> &'static str {
    match id {
        "type" => "catalog.madara_types.v1",
        "status" => "catalog.madara_statuses.v1",
        "translator" => "catalog.madara_teams.v1",
        "language" => "catalog.madara_languages.v1",
        "parody" => "catalog.madara_parodies.v1",
        _ => "catalog.madara_genres.v1",
    }
}

pub(super) fn remember(field: &str, list: &Entries) {
    if list.is_empty() {
        return;
    }
    let mut codes = std::collections::BTreeMap::<String, std::collections::BTreeSet<&str>>::new();
    for (name, code) in list {
        codes
            .entry(name.trim().to_lowercase())
            .or_default()
            .insert(code.as_str());
    }
    let mut labels = vec![];
    let mut used = std::collections::BTreeSet::new();
    let mut bytes = 0;
    for (name, code) in list {
        let name = name.trim();
        if name.is_empty()
            || name.len() > 80
            || name.contains([',', '\r', '\n'])
            || name.starts_with('@')
            || name == "-"
            || slug(code).is_err()
            || codes[&name.to_lowercase()].len() != 1
            || !used.insert(name.to_lowercase())
        {
            continue;
        }
        if bytes + name.len() > 3200 || labels.len() >= 96 {
            break;
        }
        bytes += name.len();
        labels.push(name);
    }
    if let Ok(raw) = serde_json::to_string(&labels)
        && raw.len() <= 4096
    {
        let _ = omnira_source_sdk::host::settings::set(facet(field), &raw);
    }
}

pub(super) fn learn(c: &Madara, s: &Site, doc: &Node, url: &str) {
    if !supported(s) || c.route == "allporncomic" {
        return;
    }
    for id in ["genre", "language", "parody"] {
        if (id == "language" && c.route != "nhentaiyaoi")
            || (id == "parody" && c.route != "lgbtics")
        {
            continue;
        }
        if let Ok(entries) = extract(c, s, id, url, doc) {
            remember(id, &entries);
        }
    }
}

pub(super) fn choices(fields: &mut Vec<FilterDef>) {
    catalog_choices(
        fields,
        &[
            ("genre", "Genre from catalog"),
            ("exclude", "Exclude genre from catalog"),
            ("parody", "Parody from catalog"),
            ("language", "Language from catalog"),
        ],
    );
}

pub(super) fn catalog_choices(fields: &mut Vec<FilterDef>, labels: &[(&str, &str)]) {
    for &(id, label) in labels {
        if !fields
            .iter()
            .any(|v| matches!(v,FilterDef::Text{id:name,..} if name==id))
        {
            continue;
        }
        let Some(raw) =
            omnira_source_sdk::host::settings::get(facet(id)).filter(|s| s.len() <= 4096)
        else {
            continue;
        };
        let Ok(mut options) = serde_json::from_str::<Vec<String>>(&raw) else {
            continue;
        };
        if options.is_empty()
            || options.len() > 96
            || options
                .iter()
                .any(|s| s.len() > 80 || s.contains([',', '\r', '\n']))
        {
            continue;
        }
        options.insert(0, "-".into());
        fields.push(FilterDef::Select {
            id: format!("menu_{id}"),
            label: label.into(),
            options,
        });
    }
}

pub(super) fn merge(fields: &[FilterValue]) -> ResultOf<Vec<FilterValue>> {
    let mut result = fields.to_vec();
    for id in [
        "genre",
        "exclude",
        "parody",
        "language",
        "type",
        "status",
        "translator",
    ] {
        let name = field(fields, &format!("menu_{id}"));
        if name.is_empty() || name == "-" {
            continue;
        }
        if name.len() > 80 || name.contains(',') || name.starts_with('@') {
            return Err(INVALID.into());
        }
        let token = format!("@{name}");
        if let Some(entry) = result.iter_mut().find(|v| v.id == id) {
            if !entry.value.trim().is_empty() && entry.value.trim() != token {
                return Err(INVALID.into());
            }
            entry.value = token;
        } else {
            result.push(FilterValue {
                id: id.into(),
                value: token,
            });
        }
    }
    Ok(result)
}

// Genre controls for the related illustrated families. All four look up a
// public roster on demand and leave the old slug/ID filter intact.
#[derive(Clone, Copy)]
pub enum GenreMenu {
    YiiMadara,
    YiiManga,
    Zin { home: bool },
    ZManga,
}

impl GenreMenu {
    pub fn fields(self, defs: &mut Vec<FilterDef>) {
        choices(defs);
    }

    fn entries(self, s: &Site, doc: &Node) -> ResultOf<Entries> {
        let mut entries = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        if matches!(self, Self::ZManga) {
            for node in doc
                .select("div.custom-checkbox:has(input[name='genre[]'])")?
                .into_iter()
                .take(512)
            {
                let Some(input) = node.select_first("input[name='genre[]']")? else {
                    continue;
                };
                let Some(code) = input.attr("value") else {
                    continue;
                };
                let Some(name) = text(&node, "input[name='genre[]'] + *")?.or(input.attr("id"))
                else {
                    continue;
                };
                if slug(&code).is_ok() && seen.insert(code.clone()) {
                    entries.push((name, code));
                }
            }
            return Ok(entries);
        }
        let selector = match self {
            Self::YiiMadara => "a[href*='genre/']",
            Self::YiiManga => {
                ".genre-list a, a.item-nav[href*='/genre/'], a.item-nav-mb[href*='/genre/']"
            }
            Self::Zin { .. } => ".menu-item-object-wp-manga-genre a",
            Self::ZManga => return Err(UNSUPPORTED.into()),
        };
        for anchor in doc.select(selector)?.into_iter().take(512) {
            let Some(href) = anchor.attr("href") else {
                continue;
            };
            let Ok(url) = absolute(&format!("{}/", s.base), &href) else {
                continue;
            };
            let Ok(path) = s.path(&url) else { continue };
            let code = match self {
                Self::YiiManga => path.split('/').nth(1),
                Self::YiiMadara => path.strip_prefix("genre/"),
                _ => path.rsplit('/').next(),
            };
            if let Some(code) = code.filter(|v| slug(v).is_ok())
                && seen.insert(code.to_owned())
            {
                entries.push((anchor.text().trim().to_owned(), code.into()));
            }
        }
        Ok(entries)
    }

    pub fn observe(self, s: &Site, doc: &Node) {
        if let Ok(entries) = self.entries(s, doc) {
            remember("genre", &entries);
        }
    }

    pub fn selected(self, s: &Site, filters: &[FilterValue]) -> ResultOf<String> {
        let merged = merge(filters)?;
        let raw = field(&merged, "genre");
        if raw.is_empty() {
            return Ok(String::new());
        }
        let mut list = None;
        let mut out = Vec::new();
        for token in raw.split(',').map(str::trim).filter(|v| !v.is_empty()) {
            if out.len() >= 24 {
                return Err(LIMIT.into());
            }
            let code = if let Some(name) = token.strip_prefix('@') {
                if list.is_none() {
                    let path = match self {
                        Self::YiiManga | Self::YiiMadara => "",
                        Self::ZManga => "/advanced-search/",
                        Self::Zin { home: true } => "/home",
                        Self::Zin { home: false } => "/",
                    };
                    let entries = self.entries(s, &s.get(&format!("{}{path}", s.base))?)?;
                    remember("genre", &entries);
                    list = Some(entries);
                }
                let mut matches = list
                    .as_ref()
                    .ok_or(INVALID)?
                    .iter()
                    .filter(|(label, _)| label.to_lowercase() == name.to_lowercase());
                let (_, code) = matches.next().ok_or(INVALID)?;
                if matches.next().is_some() {
                    return Err(INVALID.into());
                }
                code.clone()
            } else {
                slug(token)?.to_owned()
            };
            if !out.contains(&code) {
                out.push(code);
            }
        }
        if matches!(self, Self::YiiMadara | Self::YiiManga) && out.len() > 1 {
            return Err(INVALID.into());
        }
        Ok(out.join(","))
    }
}

fn allporncomic(s: &Site, input: &str, query: bool) -> ResultOf<String> {
    let url = format!("{}/wp-json/madara-child/v1/genres", s.base);
    let response = s.request(HostHttpRequest::get(&url))?;
    let json: serde_json::Value = serde_json::from_str(&response.body).map_err(|_| INVALID)?;
    let rows = json.as_array().ok_or(INVALID)?;
    if rows.len() > 4096 {
        return Err(LIMIT.into());
    }
    for item in rows {
        let Some(id) = item[0].as_u64() else {
            continue;
        };
        let Some(label) = item[1].as_str() else {
            continue;
        };
        let Some(url) = item[3].as_str() else {
            continue;
        };
        let Ok(path) = s.path(url) else {
            continue;
        };
        if input == id.to_string()
            || label.to_lowercase() == input.trim_start_matches('@').to_lowercase()
            || path.rsplit('/').next() == Some(input)
        {
            return Ok(if query { id.to_string() } else { path.into() });
        }
    }
    Err(INVALID.into())
}

pub(super) fn resolve(
    c: &Madara,
    s: &Site,
    q: &str,
    fields: &[FilterValue],
) -> ResultOf<Vec<FilterValue>> {
    let merged = merge(fields)?;
    let fields = merged.as_slice();
    if !supported(s) && !field(fields, "genre").is_empty() {
        return Err(UNSUPPORTED.into());
    }
    let mut out = fields.to_vec();
    for entry in &mut out {
        let id = entry.id.as_str();
        let input = entry.value.trim();
        if input.is_empty() {
            continue;
        }
        if c.route == "allporncomic" && id == "genre" {
            entry.value = allporncomic(s, input, !q.is_empty())?;
            continue;
        }
        let language = id == "language" && c.route == "nhentaiyaoi";
        if !language
            && !(id == "genre"
                || (id == "exclude" && c.route == "noindexscan")
                || (id == "parody" && c.route == "lgbtics"))
        {
            continue;
        }
        if !language && !input.split(',').any(|v| v.trim().starts_with('@')) {
            continue;
        }
        if id == "genre"
            && ((!q.is_empty() && c.route == "goodtoon")
                || (!q.is_empty()
                    && c.route == "nhentaiyaoi"
                    && !field(fields, "language").is_empty())
                || (c.route == "lgbtics" && !field(fields, "parody").is_empty()))
        {
            continue;
        }
        let list = roster(c, s, id)?;
        let mut values = Vec::new();
        for token in input.split(',').map(str::trim) {
            if values.len() >= 24 {
                return Err(LIMIT.into());
            }
            if !language && !token.starts_with('@') {
                values.push(slug(token)?.to_owned());
                continue;
            }
            let label = token.trim_start_matches('@').to_lowercase();
            let mut choices = list.iter().filter(|(name, code)| {
                name.trim().to_lowercase() == label || (language && code == token)
            });
            let (name, code) = choices.next().ok_or(INVALID)?;
            if choices.any(|(_, other)| other != code) {
                return Err(INVALID.into());
            }
            if language && !q.is_empty() {
                values.push(name.trim().to_owned());
            } else {
                values.push(slug(code)?.to_owned());
            }
        }
        let mut unique = std::collections::BTreeSet::new();
        values.retain(|v| unique.insert(v.clone()));
        entry.value = values.join(",");
    }
    Ok(out)
}

#[cfg(test)]
mod menu_cases {
    use super::*;

    #[test]
    fn explicit_filters_are_never_overwritten_by_menu_defaults() {
        let mut fields = [
            FilterValue {
                id: "genre".into(),
                value: "school-life".into(),
            },
            FilterValue {
                id: "menu_genre".into(),
                value: "-".into(),
            },
            FilterValue {
                id: "menu_language".into(),
                value: "Español".into(),
            },
        ];
        let resolved = merge(&fields).expect("a genre and an independent language can be combined");
        assert_eq!(field(&resolved, "genre"), "school-life");
        assert_eq!(field(&resolved, "language"), "@Español");
        fields[1].value = "Fantasy".into();
        assert!(merge(&fields).is_err());
    }
}
