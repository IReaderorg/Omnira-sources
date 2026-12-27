//! Search the library scans, not the Commons image namespace indiscriminately.
use super::*;
use nextreader_source_sdk::host::http;

pub(super) const LIMIT: u32 = 10;
pub(super) const REV: &str = "w/rest.php/v1/revision";
pub(super) const THUMB: &str = "https://thumb.wikimedia.org/wikipedia/commons/thumb";
const FIELDS: &str = "LicenseShortName%7CLicense%7CCopyrighted%7CRestrictions";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Manga,
    Manhua,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Manga => "manga",
            Self::Manhua => "manhua",
        }
    }
    pub fn lang(self) -> &'static str {
        match self {
            Self::Manga => "ja",
            Self::Manhua => "zh",
        }
    }
    pub fn term(self) -> &'static str {
        match self {
            Self::Manga => "漫画",
            Self::Manhua => "漫畫",
        }
    }
    // Both are permanent REST representations of a file-description revision.
    // The suffix lets the offline capability probe identify the catalog.
    fn view(self) -> &'static str {
        match self {
            Self::Manga => "html",
            Self::Manhua => "with_html",
        }
    }
}

pub(super) fn revision(key: &str) -> Result<u64, Failure> {
    let id = key
        .strip_prefix(REV)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(Failure::Permission)?;
    id.parse::<u64>()
        .ok()
        .filter(|v| *v > 0 && v.to_string() == id)
        .ok_or(Failure::Permission)
}

pub(super) fn identity(key: &str) -> Result<(u64, Kind), Failure> {
    let (part, suffix) = key.rsplit_once('/').ok_or(Failure::Permission)?;
    let kind = match suffix {
        "html" => Kind::Manga,
        "with_html" => Kind::Manhua,
        _ => return Err(Failure::Permission),
    };
    Ok((revision(part)?, kind))
}

fn api(args: &str) -> Result<Value, Failure> {
    let mut req = HostHttpRequest::get(format!(
        "{SITE}/w/api.php?action=query&format=json&formatversion=2&{args}&iiextmetadatafilter={FIELDS}"
    ));
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers
        .insert("Accept".into(), "application/json".into());
    req.headers.insert("Api-User-Agent".into(),"OmniraArchiveTrial/0.1 (https://github.com/IReaderorg/nextreader-sources; comic library search)".into());
    let reply = http::request(&req).map_err(|e| match e.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        "source.rate_limited" => Failure::RateLimited,
        _ => Failure::Network,
    })?;
    if reply.final_url != req.url {
        return Err(Failure::Permission);
    }
    match reply.status {
        200 => (),
        401 | 403 => return Err(Failure::Permission),
        429 => return Err(Failure::RateLimited),
        _ => return Err(Failure::Unavailable),
    }
    if reply.body.len() > 256 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let v: Value = serde_json::from_str(&reply.body).map_err(|_| Failure::InvalidResponse)?;
    if !v["error"].is_null() {
        return Err(match v["error"]["code"].as_str() {
            Some("ratelimited" | "maxlag") => Failure::RateLimited,
            _ => Failure::Unavailable,
        });
    }
    if v["batchcomplete"] != true {
        return Err(Failure::InvalidResponse);
    }
    Ok(v)
}

pub(super) fn query(kind: Kind, text: &str) -> Result<String, Failure> {
    let mut q = format!("intitle:{} filetype:pdf", kind.term());
    let text = text.trim();
    if text.len() > 180
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\\' | '|' | '*' | '~'))
    {
        return Err(Failure::InvalidResponse);
    }
    if !text.is_empty() && text != kind.term() && !kind.label().eq_ignore_ascii_case(text) {
        q.push_str(&format!(" intitle:\"{text}\""));
    }
    Ok(q)
}

pub(super) fn list(text: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
    let offset = page
        .checked_sub(1)
        .and_then(|n| n.checked_mul(LIMIT))
        .filter(|n| *n < 10000)
        .ok_or("source.limit")?;
    let (mut language, mut format) = (None, None);
    for f in filters {
        match (f.id.as_str(), f.value.as_str()) {
            ("language", v @ ("all" | "ja" | "zh")) if language.is_none() => language = Some(v),
            ("format", v @ ("all" | "manga" | "manhua")) if format.is_none() => format = Some(v),
            _ => return Err(Failure::InvalidResponse.into()),
        }
    }
    let mut out = BookPage {
        books: Vec::new(),
        has_next_page: false,
    };
    for kind in [Kind::Manga, Kind::Manhua] {
        if language.is_some_and(|v| v != "all" && v != kind.lang())
            || format.is_some_and(|v| v != "all" && v != kind.label())
            || (text.trim().eq_ignore_ascii_case("manga") && kind != Kind::Manga)
            || (text.trim().eq_ignore_ascii_case("manhua") && kind != Kind::Manhua)
        {
            continue;
        }
        let q = encode_query_component(&query(kind, text)?);
        let reply = api(&format!(
            "generator=search&gsrnamespace=6&gsrsearch={q}&gsrlimit={LIMIT}&gsroffset={offset}&prop=info%7Cimageinfo&iiprop=size%7Cmime%7Cextmetadata"
        ))?;
        let chunk = results(&reply, kind, offset)?;
        out.has_next_page |= chunk.has_next_page;
        out.books.extend(chunk.books);
    }
    Ok(out)
}

pub(super) fn results(data: &Value, kind: Kind, offset: u32) -> Result<BookPage, Failure> {
    let more = !data["continue"].is_null();
    if more && (data["continue"]["gsroffset"] != offset + LIMIT || offset + LIMIT >= 10000) {
        return Err(Failure::InvalidResponse);
    }
    let rows = match data["query"]["pages"].as_array() {
        Some(rows) if rows.len() <= LIMIT as usize => rows.as_slice(),
        None if !more && data["query"].is_null() && data["batchcomplete"] == true => &[],
        _ => return Err(Failure::InvalidResponse),
    };
    let mut ordered = std::collections::BTreeMap::new();
    for row in rows {
        let index = row["index"].as_u64().ok_or(Failure::InvalidResponse)?;
        if let Ok(scan) = Scan::from_page(row, None)
            && scan.kind == kind
        {
            let item = BookItem {
                key: format!("{SITE}/{REV}/{}/{}", scan.rev, kind.view()),
                title: scan.title,
                author: None,
                cover_url: None,
            };
            if ordered.insert(index, item).is_some() {
                return Err(Failure::InvalidResponse);
            }
        }
    }
    Ok(BookPage {
        books: ordered.into_values().collect(),
        has_next_page: more,
    })
}

pub(super) struct Scan {
    pub rev: u64,
    pub kind: Kind,
    pub library: &'static str,
    pub title: String,
    pub pages: u16,
    filename: String,
}

impl Scan {
    pub fn from_page(row: &Value, expected: Option<u64>) -> Result<Self, Failure> {
        let rev = row["lastrevid"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or(Failure::InvalidResponse)?;
        if expected.is_some_and(|v| v != rev) {
            return Err(Failure::Stale);
        }
        let Some([info]) = row["imageinfo"].as_array().map(Vec::as_slice) else {
            return Err(Failure::Removed);
        };
        let e = &info["extmetadata"];
        if row["ns"] != 6
            || info["mime"] != "application/pdf"
            || e["License"]["value"] != "pd"
            || e["Copyrighted"]["value"] != "False"
            || e["LicenseShortName"]["value"] != "Public domain"
            || e["Restrictions"]["value"] != ""
        {
            return Err(Failure::Permission);
        }
        let filename = row["title"]
            .as_str()
            .and_then(|s| s.strip_prefix("File:"))
            .filter(|s| {
                s.len() <= 220
                    && !s.contains(['/', '\\', '?', '#', '%'])
                    && !s.contains("..")
                    && !s.chars().any(char::is_control)
            })
            .ok_or(Failure::Permission)?;
        let (shelf, name) = filename
            .strip_suffix(".pdf")
            .and_then(|v| v.split_once(' '))
            .ok_or(Failure::Permission)?;
        let (kind, library) = match shelf {
            s if s.starts_with("NDL")
                && s.len() > 3
                && s[3..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                (Kind::Manga, "National Diet Library of Japan")
            }
            s if s.starts_with("WUL-") => (Kind::Manga, "Waseda University Library"),
            s if s.starts_with("NLC") => (Kind::Manhua, "National Library of China"),
            s if s.starts_with("WZLib-DB-") => (Kind::Manhua, "Wenzhou Library"),
            _ => return Err(Failure::Permission),
        };
        if !name.contains(kind.term())
            || [
                "小説",
                "小說",
                "小说",
                "評論",
                "論叢",
                "論文",
                "教程",
                "研究",
                "作法",
                "描き方",
                "教科書",
                "技法",
                "入門",
                "漫画史",
                "漫畫史",
                "画法",
                "畫法",
                "春画",
                "春宮",
            ]
            .iter()
            .any(|v| name.contains(v))
        {
            return Err(Failure::Permission);
        }
        let pages = info["pagecount"]
            .as_u64()
            .filter(|n| (2..=512).contains(n))
            .ok_or(Failure::Unsupported)? as u16;
        Ok(Self {
            rev,
            kind,
            library,
            title: format!("{name} · {shelf}"),
            pages,
            filename: filename.into(),
        })
    }

    pub fn fetch(id: u64, kind: Option<Kind>) -> Result<(Self, Value), Failure> {
        let mut data = api(&format!(
            "revids={id}&prop=info%7Cimageinfo&iiprop=size%7Cmime%7Cextmetadata%7Curl&iiurlwidth=1280"
        ))?;
        if !data["continue"].is_null() {
            return Err(Failure::InvalidResponse);
        }
        let Some([row]) = data["query"]["pages"].as_array().map(Vec::as_slice) else {
            return Err(Failure::Removed);
        };
        let scan = Self::from_page(row, Some(id))?;
        if kind.is_some_and(|k| k != scan.kind) {
            return Err(Failure::Permission);
        }
        Ok((scan, data["query"]["pages"][0].take()))
    }

    pub fn offline(&self) -> bool {
        self.pages <= 128
    }

    pub(super) fn template<'a>(&self, row: &'a Value) -> Result<&'a str, Failure> {
        let url = row["imageinfo"][0]["thumburl"]
            .as_str()
            .ok_or(Failure::Unavailable)?
            .split('?')
            .next()
            .ok_or(Failure::InvalidResponse)?;
        let path = url.strip_prefix(THUMB).ok_or(Failure::Permission)?;
        let name = encode_query_component(&self.filename.replace(' ', "_"));
        let (shard, file) = path.split_at_checked(6).ok_or(Failure::Permission)?;
        let b = shard.as_bytes();
        if b[0] != b'/'
            || b[2] != b'/'
            || b[5] != b'/'
            || b[1] != b[3]
            || !b[3..5].iter().all(u8::is_ascii_hexdigit)
            || ![500, 960, 1280]
                .iter()
                .any(|w| file == format!("{name}/page1-{w}px-{name}.jpg"))
        {
            return Err(Failure::Permission);
        }
        Ok(url)
    }

    pub fn urls(&self, row: &Value) -> Result<Vec<String>, Failure> {
        let template = self.template(row)?;
        Ok((1..=self.pages)
            .map(|n| template.replacen("/page1-", &format!("/page{n}-"), 1))
            .collect())
    }
}
