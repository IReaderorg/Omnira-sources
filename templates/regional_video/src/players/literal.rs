// SPDX-License-Identifier: Apache-2.0
//! A bounded reader for a displayed player's literal option lists. Accept
//! quoted text, plain flags and integers. Never interpret expressions,
//! concatenate strings, inspect hidden inputs, unpack code or follow URLs.
use crate::web::Result;
use omnira_source_sdk::capabilities::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Jw,
    Vidoza,
    Goodstream,
    Wibu,
    Secvideo,
}

impl Layout {
    pub fn field(self) -> &'static str {
        match self {
            Self::Jw => "sources",
            Self::Vidoza => "sourcesCode",
            Self::Goodstream | Self::Secvideo => "file",
            Self::Wibu => "src",
        }
    }
}

#[derive(Clone, Copy)]
struct Value<'a> {
    raw: &'a str,
    quoted: bool,
}

#[derive(Default)]
pub struct Entry<'a> {
    fields: Vec<(&'a str, Value<'a>)>,
    unsupported: bool,
}

impl<'a> Entry<'a> {
    pub(super) fn listed(data: &[(&'a str, Option<&'a str>)]) -> Self {
        let fields = data
            .iter()
            .filter_map(|&(key, value)| {
                Some((
                    key,
                    Value {
                        raw: value?,
                        quoted: true,
                    },
                ))
            })
            .collect();
        Self {
            fields,
            unsupported: false,
        }
    }

    pub fn text(&self, key: &str) -> Option<&'a str> {
        self.fields
            .iter()
            .find_map(|&(k, v)| (k == key && v.quoted).then_some(v.raw))
    }

    pub fn get(&self, key: &str) -> Option<&'a str> {
        self.fields
            .iter()
            .find_map(|&(k, v)| (k == key).then_some(v.raw))
    }
}

#[derive(Default)]
pub struct List<'a> {
    pub video: Vec<Entry<'a>>,
    pub captions: Vec<Entry<'a>>,
    pub title: Option<&'a str>,
    pub fallback_height: Option<u32>,
}

struct Cursor<'a>(&'a str);

impl<'a> Cursor<'a> {
    fn consume(&mut self, c: char) -> bool {
        let Some(tail) = self.0.trim_start().strip_prefix(c) else {
            return false;
        };
        self.0 = tail.trim_start();
        true
    }

    fn need(&mut self, c: char) -> Result<()> {
        self.consume(c)
            .then_some(())
            .ok_or(Failure::InvalidResponse)
    }

    fn quoted(&mut self) -> Result<&'a str> {
        self.bounded_string(4096)
    }

    fn bounded_string(&mut self, limit: usize) -> Result<&'a str> {
        let Some(q @ ('"' | '\'')) = self.0.chars().next() else {
            return Err(Failure::Unavailable);
        };
        let (value, tail) = self.0[1..].split_once(q).ok_or(Failure::InvalidResponse)?;
        if value.len() > limit || value.contains(['\\', '<', '>', '$', '\r', '\n', '\0']) {
            return Err(Failure::Unavailable);
        }
        self.0 = tail.trim_start();
        Ok(value)
    }

    fn field(&mut self) -> Result<&'a str> {
        let key = if self.0.starts_with(['"', '\'']) {
            self.quoted()?
        } else {
            let len = self
                .0
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            let (name, tail) = self.0.split_at(len);
            self.0 = tail.trim_start();
            name
        };
        if key.is_empty() || key.len() > 48 {
            return Err(Failure::InvalidResponse);
        }
        self.need(':')?;
        Ok(key)
    }

    fn scalar(&mut self) -> Result<Value<'a>> {
        if self.0.starts_with(['"', '\'']) {
            return Ok(Value {
                raw: self.quoted()?,
                quoted: true,
            });
        }
        let len = self.0.bytes().take_while(u8::is_ascii_alphanumeric).count();
        let (value, tail) = self.0.split_at(len);
        if value.is_empty()
            || value.len() > 20
            || !(matches!(value, "true" | "false" | "null")
                || value.bytes().all(|v| v.is_ascii_digit()))
        {
            return Err(Failure::Unavailable);
        }
        self.0 = tail.trim_start();
        Ok(Value {
            raw: value,
            quoted: false,
        })
    }

    fn entry(&mut self) -> Result<Entry<'a>> {
        let mut row = Entry::default();
        self.need('{')?;
        while !self.consume('}') {
            let key = self.field()?;
            if row.fields.len() >= 16 || row.get(key).is_some() {
                return Err(Failure::InvalidResponse);
            }
            let value = self.scalar()?;
            if !matches!(
                key,
                "file"
                    | "src"
                    | "kind"
                    | "type"
                    | "res"
                    | "label"
                    | "height"
                    | "language"
                    | "lang"
                    | "srclang"
                    | "default"
                    | "expiresAt"
                    | "expires_at"
            ) {
                // An unrecognized control may require extra rights. Ignore the
                // entire row, including its file, without losing usable peers.
                row.unsupported = true;
            }
            row.fields.push((key, value));
            if self.consume('}') {
                break;
            }
            self.need(',')?;
        }
        Ok(row)
    }

    fn entries(&mut self) -> Result<Vec<Entry<'a>>> {
        self.need('[')?;
        let mut entries = Vec::new();
        let mut count = 0;
        while !self.consume(']') {
            count += 1;
            if count > 64 {
                return Err(Failure::InvalidResponse);
            }
            let row = self.entry()?;
            if !row.unsupported {
                entries.push(row);
            }
            if self.consume(']') {
                break;
            }
            self.need(',')?;
        }
        Ok(entries)
    }
}

fn identifier(raw: &str) -> bool {
    (1..=64).contains(&raw.len())
        && raw
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn configuration<'a>(text: &'a str, layout: Layout) -> Result<Cursor<'a>> {
    let text = text.trim().trim_end_matches(';').trim_end();
    if text.len() > 65536 {
        return Err(Failure::InvalidResponse);
    }
    let object = if layout == Layout::Secvideo && text.contains("new Playerjs(") {
        let (before, tail) = text
            .split_once("new Playerjs(")
            .ok_or(Failure::Unavailable)?;
        let before = before.trim();
        if !before.is_empty() {
            let assignment = before.strip_suffix('=').ok_or(Failure::Unavailable)?.trim();
            let name = ["const ", "var ", "let "]
                .into_iter()
                .find_map(|kw| assignment.strip_prefix(kw))
                .unwrap_or(assignment);
            if !identifier(name) {
                return Err(Failure::Unavailable);
            }
        }
        tail.strip_suffix(')')
            .map(str::trim)
            .ok_or(Failure::Unavailable)?
    } else if text.starts_with('{') {
        text
    } else if let Some(script) = text.strip_prefix("jwplayer(") {
        let mut cursor = Cursor(script.trim_start());
        if !identifier(cursor.quoted()?) {
            return Err(Failure::Unavailable);
        }
        cursor.need(')')?;
        cursor
            .0
            .strip_prefix(".setup(")
            .and_then(|v| v.strip_suffix(')'))
            .map(str::trim)
            .ok_or(Failure::Unavailable)?
    } else {
        let (name, object) = text.split_once('=').ok_or(Failure::Unavailable)?;
        let name = name.trim();
        let id = ["const ", "var ", "let "]
            .into_iter()
            .find_map(|kw| name.strip_prefix(kw))
            .unwrap_or(name)
            .trim();
        if !identifier(id) || !object.trim_start().starts_with('{') {
            return Err(Failure::Unavailable);
        }
        object.trim()
    };
    if !object.contains(layout.field()) {
        return Err(Failure::Unavailable);
    }
    Ok(Cursor(object))
}

// SecvideoOnline publishes comma-separated [label]URL entries as static
// file and subtitle values. Parse the two fields in a single configuration.
// A label containing a URL, data URI, header or transformation is not a tag.
fn labelled(text: &str, caption: bool) -> Result<Vec<Entry<'_>>> {
    let mut rows = Vec::new();
    for (i, raw) in text.split(',').enumerate() {
        if i >= 32 {
            return Err(Failure::InvalidResponse);
        }
        let Some((tag, path)) = raw.trim().strip_prefix('[').and_then(|v| v.split_once(']')) else {
            continue;
        };
        let tag = tag.trim();
        let path = path.trim();
        if tag.is_empty()
            || tag.len() > 128
            || tag.contains(['[', ':', '/', '@', '?'])
            || !path.starts_with("https://")
            || path.contains(['[', ']'])
        {
            continue;
        }
        rows.push(Entry::listed(&[
            ("file", Some(path)),
            ("label", Some(tag)),
            ("kind", caption.then_some("subtitles")),
        ]));
    }
    Ok(rows)
}

/// These schemas share scalar and array syntax but do not share URL
/// fields. A second primary list or an ambiguous media identity is refused.
pub fn parse(text: &str, layout: Layout) -> Result<List<'_>> {
    let mut cursor = configuration(text, layout)?;
    cursor.need('{')?;
    let mut fields = Vec::new();
    let mut result = List::default();
    let mut single = Entry::default();
    while !cursor.consume('}') {
        let key = cursor.field()?;
        if fields.len() >= 32 || fields.contains(&key) {
            return Err(Failure::InvalidResponse);
        }
        fields.push(key);
        match key {
            "sources" if matches!(layout, Layout::Jw | Layout::Goodstream | Layout::Wibu) => {
                result.video = cursor.entries()?;
            }
            "sourcesCode" if layout == Layout::Vidoza => result.video = cursor.entries()?,
            "file" | "src" | "type" | "label" | "language" | "lang" | "res" | "expiresAt"
            | "expires_at"
                if matches!(layout, Layout::Goodstream | Layout::Wibu) =>
            {
                single.fields.push((key, cursor.scalar()?));
            }
            "file" if layout == Layout::Secvideo => {
                result.video = labelled(cursor.bounded_string(32768)?, false)?;
            }
            "subtitle" if layout == Layout::Secvideo => {
                result.captions = labelled(cursor.bounded_string(32768)?, true)?;
            }
            "id" if layout == Layout::Secvideo => {
                if !identifier(cursor.quoted()?) {
                    return Err(Failure::InvalidResponse);
                }
            }
            "tracks" if layout != Layout::Secvideo => result.captions = cursor.entries()?,
            "title" => result.title = Some(cursor.quoted()?),
            // Scalar display options convey neither permission nor identity.
            "poster"
            | "image"
            | "width"
            | "height"
            | "aspectratio"
            | "controls"
            | "autostart"
            | "stretching"
            | "preload"
            | "primary"
            | "playbackRateControls"
            | "mute"
            | "volume"
            | "repeat"
            | "displaytitle"
            | "displaydescription" => {
                cursor.scalar()?;
            }
            "drm" | "license" | "key" | "headers" | "skinToken" | "encrypted" | "protected"
            | "premium" | "token" | "referer" | "referrer" | "cookie" | "private"
            | "authorization" | "password" | "requiresLogin" | "trailer" | "preview" => {
                return Err(Failure::Permission);
            }
            _ => return Err(Failure::Unavailable),
        }
        if cursor.consume('}') {
            break;
        }
        cursor.need(',')?;
    }
    if !single.fields.is_empty() {
        if fields.contains(&"sources")
            || single.text(layout.field()).is_none()
            || single.get("src").is_some() && single.get("file").is_some()
        {
            return Err(Failure::InvalidResponse);
        }
        result.video.push(single);
    }
    if !cursor.0.is_empty() || result.video.len() + result.captions.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    if result.video.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playerjs_explicit_labels_belong_to_one_declaration() {
        let raw = r#"var movie = new Playerjs({id:"player", file:"[720p]https://a.example.org/A.mp4,[480p]https://b.example.org/B.mp4",subtitle:"[English]https://cc.example.org/C.srt"});"#;
        let listed = parse(raw, Layout::Secvideo).expect("one declaration");
        assert_eq!(listed.video.len(), 2);
        assert_eq!(listed.captions.len(), 1);
        assert_eq!(listed.video[1].text("label"), Some("480p"));
        assert_eq!(listed.captions[0].text("label"), Some("English"));
        assert!(parse(raw, Layout::Jw).is_err());
        assert!(
            parse(
                "new Playerjs({file:'[480p]https://media.example.org/a.mp4'+value});",
                Layout::Secvideo
            )
            .is_err()
        );
        assert!(
            parse(
                "new Playerjs({file:'https://media.example.org/a.mp4'});",
                Layout::Secvideo
            )
            .is_err()
        );
    }

    #[test]
    fn single_public_file_belongs_to_the_goodstream_schema_only() {
        let raw = r#"var player = {file: "https://media.example.org/movie.mp4", label:"720p",};"#;
        let choices = parse(raw, Layout::Goodstream).expect("declared file");
        assert_eq!(choices.video.len(), 1);
        assert_eq!(choices.video[0].text("label"), Some("720p"));
        assert!(parse(raw, Layout::Jw).is_err());
        for other in [
            "{file:'https://a.example.org/a.mp4', sources:[{file:'https://b.example.org/b.mp4'}]}",
            "{file:'https://a.example.org/a.mp4', file:'https://b.example.org/b.mp4'}",
            "{file:pick(), label:'720p'}",
            "{file:'https://a.example.org/a.mp4', headers:{}}",
        ] {
            assert!(parse(other, Layout::Goodstream).is_err());
        }
    }

    #[test]
    fn direct_literal_options_only() {
        let jw = r#"jwplayer("vplayer").setup({sources:[{file:"/watch.mp4",label:"720p",},],
            tracks:[{file:"/cc.vtt",kind:'captions',label:'English'}], controls:true,});"#;
        let raw = parse(jw, Layout::Jw).expect("visible choices");
        assert_eq!(raw.video[0].text("file"), Some("/watch.mp4"));
        assert_eq!(raw.captions[0].text("kind"), Some("captions"));
        let source = r#"var options = {sourcesCode:[{src:"/quiet.mp4",res:720}]};"#;
        assert_eq!(
            parse(source, Layout::Vidoza).expect("file").video[0].get("res"),
            Some("720")
        );
        assert!(parse(source, Layout::Jw).is_err());
    }

    #[test]
    fn dynamic_or_ambiguous_configs_are_not_media() {
        for raw in [
            "{sources:[{file:'/x.mp4'+value}]}",
            "{sources:[{file:'/x.mp4',file:'/y.mp4'}]}",
            "{sources:[{file:'/x.mp4'}],sources:[{file:'/y.mp4'}]}",
            "{sources:[{file:'/x.mp4'}],headers:{}}",
            "{sources:[{file:remote}]}",
            "eval({sources:[{file:'/x.mp4'}]})",
            "{sources:[{file:'/x.mp4'}]};play()",
            "{sources:[{file:'/x.mp4',drm:true}]}",
        ] {
            assert!(parse(raw, Layout::Jw).is_err());
        }
    }
}
