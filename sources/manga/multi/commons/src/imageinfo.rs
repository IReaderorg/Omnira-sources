//! One public metadata request per selected document. Only the approved JPEG
//! rendition can leave the guest. PDF addresses never reach the image reader.
use super::*;
use nextreader_source_sdk::{host::http, simple::encode_query_component};
use serde_json::Value;

impl Scan {
    fn width(&self) -> u16 {
        if self.id == 132856446 { 960 } else { 1280 }
    }

    pub fn fetch(&self) -> Result<String, Failure> {
        let mut request = HostHttpRequest::get(format!(
            "{SITE}/w/api.php?action=query&format=json&formatversion=2&pageids={}&prop=imageinfo&iiprop=url%7Csize%7Cmime%7Csha1%7Cextmetadata&iiextmetadatafilter=LicenseShortName%7CLicense%7CCopyrighted%7CRestrictions&iiurlwidth={}",
            self.id,
            self.width()
        ));
        request.use_cookies = false;
        request.allow_redirects = false;
        request
            .headers
            .insert("Accept".into(), "application/json".into());
        request.headers.insert("Api-User-Agent".into(),
            "OmniraSourceTrial/0.1 (https://github.com/IReaderorg/nextreader-sources; Commons Comics)".into());
        let reply = http::request(&request).map_err(|e| match e.as_str() {
            "source.permission" => Failure::Permission,
            "source.rate_limited" => Failure::RateLimited,
            _ => Failure::Network,
        })?;
        if reply.final_url != request.url {
            return Err(Failure::Permission);
        }
        match reply.status {
            200 => (),
            401 | 403 => return Err(Failure::Permission),
            429 => return Err(Failure::RateLimited),
            _ => return Err(Failure::Unavailable),
        }
        if reply.body.len() > 65536 {
            return Err(Failure::InvalidResponse);
        }
        let body: Value =
            serde_json::from_str(&reply.body).map_err(|_| Failure::InvalidResponse)?;
        self.review(&body).map(String::from)
    }

    pub fn review<'a>(&self, response: &'a Value) -> Result<&'a str, Failure> {
        if !response["error"].is_null() || !response["continue"].is_null() {
            return Err(Failure::Unavailable);
        }
        let Some([page]) = response["query"]["pages"].as_array().map(Vec::as_slice) else {
            return Err(Failure::InvalidResponse);
        };
        if page["pageid"] != self.id
            || page["ns"] != 6
            || page["title"] != format!("File:{}.pdf", self.title)
        {
            return Err(Failure::Stale);
        }
        let Some([info]) = page["imageinfo"].as_array().map(Vec::as_slice) else {
            return Err(Failure::Removed);
        };
        if info["mime"] != "application/pdf"
            || info["sha1"] != self.sha1
            || info["pagecount"] != self.pages
        {
            return Err(Failure::Stale);
        }
        let rights = &info["extmetadata"];
        if rights["License"]["value"] != "pd"
            || rights["LicenseShortName"]["value"] != "Public domain"
            || rights["Copyrighted"]["value"] != "False"
            || rights["Restrictions"]["value"] != ""
        {
            return Err(Failure::Permission);
        }

        // Discard attribution-query parameters. Match the complete, encoded
        // filename twice and the two Wikimedia shard directories exactly.
        let url = info["thumburl"]
            .as_str()
            .ok_or(Failure::Unavailable)?
            .split('?')
            .next()
            .ok_or(Failure::InvalidResponse)?;
        let path = url.strip_prefix(THUMBS).ok_or(Failure::Permission)?;
        let name = encode_query_component(&self.title.replace(' ', "_"));
        let (shard, file) = path.split_at_checked(6).ok_or(Failure::InvalidResponse)?;
        let b = shard.as_bytes();
        if b[0] != b'/'
            || b[2] != b'/'
            || b[5] != b'/'
            || b[1] != b[3]
            || !b[3..5].iter().all(u8::is_ascii_hexdigit)
            || file != format!("{name}.pdf/page1-{}px-{name}.pdf.jpg", self.width())
        {
            return Err(Failure::Permission);
        }
        Ok(url)
    }
}
