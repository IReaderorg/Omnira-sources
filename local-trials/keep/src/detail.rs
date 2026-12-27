use super::{CREDIT, DATE, Episode, Failure, LICENSE, PUBLISHER, SITE};
use nextreader_source_sdk::{
    host::{html::Node, http},
    protocol::HostHttpRequest,
};

pub(super) const IMAGE: &str = "/downloadFileByFileid.do?fileid=";
pub(super) const PARAM: &str = "&file_idntfc_key=";
const NOTICE: &str = "본저작물은“공공누리”제1유형:출처표시조건에따라이용할수있습니다.";

pub(super) struct Picture {
    pub url: String,
    pub alt: String,
}

pub(super) struct Evidence {
    pub title: String,
    pub publisher: String,
    pub date: String,
    pub license: String,
    pub notice: String,
    pub images: Vec<String>,
}

fn select(node: &Node, selector: &str) -> Result<Vec<Node>, Failure> {
    node.select(selector).map_err(|_| Failure::InvalidResponse)
}

fn one(node: &Node, selector: &str) -> Result<Node, Failure> {
    let mut nodes = select(node, selector)?;
    if nodes.len() != 1 {
        return Err(Failure::InvalidResponse);
    }
    nodes.pop().ok_or(Failure::InvalidResponse)
}

fn extract(body: &str) -> Result<Evidence, Failure> {
    if body.len() > 512 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let doc = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
    let title = one(&doc, ".table-view-header h3 span")?.text();
    let mut publisher = None;
    let mut date = None;
    for label in select(&doc, ".table-view dl .list")? {
        let slot = match one(&label, "dt")?.text().trim() {
            "출처" => &mut publisher,
            "등록일" => &mut date,
            _ => continue,
        };
        if slot.replace(one(&label, "dd")?.text()).is_some() {
            return Err(Failure::InvalidResponse);
        }
    }
    let grant = one(&doc, ".opentype")?;
    let license = one(&grant, "a")?.attr("href").ok_or(Failure::Permission)?;
    let notice = one(&grant, "p")?.text();
    let body = one(&doc, ".table-view-content")?;
    let images = select(&body, "img")?;
    if images.len() != 10 {
        return Err(Failure::Stale);
    }
    Ok(Evidence {
        title,
        publisher: publisher.ok_or(Failure::Permission)?,
        date: date.ok_or(Failure::Stale)?,
        license,
        notice,
        images: images
            .iter()
            .map(|node| node.attr("src").ok_or(Failure::InvalidResponse))
            .collect::<Result<_, _>>()?,
    })
}

// The host's HTML parser decodes attribute entities. Only the observed relative JPEG
// endpoint is allowed. Never use its changing query as a key, title or diagnostic.
fn file_id(src: &str) -> Result<&str, Failure> {
    let (id, value) = src
        .strip_prefix(IMAGE)
        .and_then(|tail| tail.split_once(PARAM))
        .ok_or(Failure::Permission)?;
    if !(1..=12).contains(&id.len())
        || !id.bytes().all(|b| b.is_ascii_digit())
        || value.len() != 32
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(id)
}

impl Evidence {
    pub(super) fn pages(self, episode: &Episode) -> Result<Vec<Picture>, Failure> {
        if self.publisher.trim() != PUBLISHER
            || self.license != LICENSE
            || self.notice.split_whitespace().collect::<String>() != NOTICE
        {
            return Err(Failure::Permission);
        }
        if self.title.trim() != episode.title()
            || self.date.trim() != DATE
            || self.images.len() != 10
        {
            return Err(Failure::Stale);
        }
        let mut seen = Vec::with_capacity(10);
        self.images
            .iter()
            .enumerate()
            .map(|(index, src)| {
                let id = file_id(src)?;
                if seen.contains(&id) {
                    return Err(Failure::InvalidResponse);
                }
                seen.push(id);
                let mut alt = format!("{} · {}쪽", episode.title(), index + 1);
                if index == 0 {
                    // Image labels must be plain, single-line text for the library copy.
                    // The full episode, KOGL and policy links live in BookDetails.
                    alt.push_str(&format!(
                        " · {PUBLISHER} · {DATE} · {CREDIT} · 콘텐츠 번호 {}",
                        episode.id
                    ));
                }
                Ok(Picture {
                    url: format!("{SITE}{src}"),
                    alt,
                })
            })
            .collect()
    }
}

pub(super) fn read(episode: &Episode) -> Result<Vec<Picture>, Failure> {
    let mut req = HostHttpRequest::get(episode.url());
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers.insert("Accept".into(), "text/html".into());
    let reply = http::request(&req).map_err(|_| Failure::Network)?;
    if reply.final_url != req.url {
        return Err(Failure::Permission);
    }
    match reply.status {
        200 => extract(&reply.body)?.pages(episode),
        401 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        _ => Err(Failure::Unavailable),
    }
}
