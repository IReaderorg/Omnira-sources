// SPDX-License-Identifier: Apache-2.0
use omnira_cartoony_public::{Feed, Records};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookItem, BookPage},
    templates::playback::Links,
};
use std::collections::BTreeMap;

struct CleanWatch;

// This is the sole playlist read. Neither an item key nor an entry can
// supply another playlist address or cause any third-party request.
const PATH:&str = "/med1245/cartoonyrepo/refs/heads/master/cleanwatch_playlist.m3u";

struct Item<'a> {
    key:String, title:&'a str, category:&'a str, file:&'a str,
}

fn attr<'a>(line:&'a str,name:&str)->Option<&'a str>{
    let (_,rest)=line.split_once(&format!(" {name}=\""))?;
    let (val,_)=rest.split_once('"')?;
    Some(val.trim())
}

// The upstream playlist mixes VOD and live HLS. Only an explicit film group
// and a positive EXTINF duration identify a finite adaptive title here.
fn film_hls(fields: &str) -> bool {
    let Some((metadata, _)) = fields.rsplit_once(',') else {
        return false;
    };
    let duration = metadata
        .split_ascii_whitespace()
        .next()
        .and_then(|value| value.parse::<u32>().ok());
    duration.is_some_and(|seconds| seconds > 0)
        && metadata.matches(" group-title=").count() == 1
        && attr(metadata, "group-title").is_some_and(|group| {
            matches!(
                group.to_ascii_lowercase().as_str(),
                "movies" | "films" | "أفلام" | "أفلام عربية"
            )
        })
}

// Stable non-authorizing identity, independent of feed order and host
// architecture. No link or signed parameter is exported in a work key.
fn id(chunks:&[&str]) -> String {
    let mut hash=0xcbf29ce484222325u64;
    for field in chunks {
        for byte in field.bytes().chain([0xff]) {
            hash=(hash^u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    format!("movie/{hash:016x}")
}

fn parse(body:&str)->Result<Vec<Item<'_>>> {
    let mut lines=body.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|s|!s.is_empty());
    let header=lines.next().ok_or(Failure::InvalidResponse)?;
    if header.split_whitespace().next()!=Some("#EXTM3U") {return Err(Failure::InvalidResponse);}
    let mut info=None;
    let mut seen=BTreeMap::new();
    let mut items=Vec::new();
    for row in lines {
        if row.len()>8192 || row.chars().any(char::is_control) {return Err(Failure::InvalidResponse);}
        if row.starts_with("#EXT-X-") {return Err(Failure::Unsupported);}
        if let Some(fields)=row.strip_prefix("#EXTINF:") {
            info=Some(fields);
            continue;
        }
        let Some(fields)=info.take() else {continue};
        // A playback directive between the label and URL consumes the row.
        if !row.starts_with("https://")
            || !(row.ends_with(".mp4") || row.ends_with(".m3u8") && film_hls(fields))
            || row.contains(['|','?','#','@','%','\\']) || row.matches("://").count()!=1
            || row[8..].split('/').any(|v|matches!(v.to_ascii_lowercase().as_str(),"."|".."|"embed"|"proxy"|"trailer"|"preview"|"live"|"drm"|"ads"|""))
            || omnira_regional_video::media::video(row,None,CleanWatch::NAME,None,None,None,"").is_none()
        {continue;}
        let Some((metadata,title))=fields.rsplit_once(',') else {continue};
        let title=title.trim();
        let category=attr(metadata,"group-title").unwrap_or_default();
        let lower=format!("{metadata} {title}").to_lowercase();
        if title.is_empty() || title.len()>512 || category.len()>96
            || ["channels","live","قنوات","drm","license","user-agent","headers","referer","cookie",
                "adult","xxx","18+","nsfw","للكبار","catchup","timeshift","recordable"]
                .iter().any(|&s|lower.contains(s))
        {continue;}
        let key=id(&[attr(metadata,"tvg-id").unwrap_or_default(),title,category,row]);
        if let Some(other)=seen.insert(key.clone(),(title,category,row)) {
            if other!=(title,category,row) {return Err(Failure::Stale);}
            continue;
        }
        if items.len()>=4096 {return Err(Failure::InvalidResponse);}
        items.push(Item{key,title,category,file:row});
    }
    Ok(items)
}

fn browse(query:Option<&str>, n:u32)->Result<BookPage>{
    let data=CleanWatch::catalog()?;
    let needle=query.map(str::to_lowercase);
    let mut rows=parse(&data)?.into_iter()
        .filter(|item|needle.as_deref().is_none_or(|q|item.title.to_lowercase().contains(q)))
        .skip((n as usize-1)*64);
    let books=rows.by_ref().take(64).map(|row|BookItem{
        key:format!("{}/{}",CleanWatch::BASE,row.key),title:row.title.into(),author:None,cover_url:None,
    }).collect();
    Ok(BookPage{books,has_next_page:rows.next().is_some()})
}

fn selected<'a>(key:&str,data:&'a str)->Result<Item<'a>>{
    parse(data)?.into_iter().find(|v|v.key==key).ok_or(Failure::Stale)
}

impl Records for CleanWatch {
    fn catalog()->Result<String>{
        web::fetch::<Self>(&format!("{}{PATH}",Self::BASE))
    }
}

impl Web for CleanWatch {
    const ID: &'static str = "org.omnira.ar.cleanwatch";
    const KEY: &'static str = "cleanwatch";
    const NAME: &'static str = "CleanWatch";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://raw.githubusercontent.com";
    const INFO: &'static str = "الأفلام ذات روابط العرض المباشرة في قائمة كلين واتش العامة.";
    const LISTS: &'static [(&'static str,&'static str)] = &[("movies","الأفلام")];

    fn list(id:&str,n:u32)->Result<BookPage>{
        if id!="movies"{return Err(Failure::Unsupported);}
        browse(None,n)
    }

    fn search(q:&str,n:u32)->Result<BookPage>{
        browse(Some(q),n)
    }

    fn kind(path:&str)->Result<&'static str>{
        Self::playable(path).then_some("movie").ok_or(Failure::InvalidResponse)
    }

    fn details(path:&str,body:&str)->Result<BookDetails>{
        let item=selected(path,body)?;
        let genres=if item.category.is_empty(){vec![]}else{vec![item.category.to_owned()]};
        Ok(BookDetails{
            key:format!("{}/{path}",Self::BASE),title:item.title.into(),
            author:None,description:None,cover_url:None,status:None,genres,
        })
    }

    fn episodes(path:&str,body:&str)->Result<Vec<Episode>>{
        web::film::<Self>(path,selected(path,body)?.title)
    }

    fn playable(path:&str)->bool {
        path.strip_prefix("movie/").is_some_and(|k|k.len()==16 &&
            k.bytes().all(|b|b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
    }

    fn load(handle:&str,links:&mut Links)->Result<()> {
        let feed=Self::catalog()?;
        let row=selected(handle,&feed)?;
        if !omnira_cartoony_public::add::<Self>(links,row.file,Some(row.title))? {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Feed<CleanWatch>, 3>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_movies_require_a_single_finite_film_classification() {
        assert!(film_hls(r#"8100 group-title="Movies",One"#));
        for fields in [
            r#"-1 group-title="Movies",One"#,
            r#"0 group-title="Movies",One"#,
            r#"8000 group-title="Channels",One"#,
            r#"8000 group-title="Movies" group-title="TV",One"#,
            "8000,One",
        ] {
            assert!(!film_hls(fields));
        }
    }

    #[test]
    fn playlist_options_and_live_channels_never_become_movies() {
        let rows=parse(concat!("#EXTM3U\n",
            "#EXTINF:-1 group-title=\"Channels\",News\nhttps://video.example.org/news.mp4\n",
            "#EXTINF:-1,Conditional\n#EXTVLCOPT:http-referrer=blocked\nhttps://video.example.org/video.mp4\n",
            "#EXTINF:-1,Series\nhttps://video.example.org/playlist.m3u8\n",
            "#EXTINF:-1,Example\nhttps://media.example.org/one.mp4\n")).expect("playlist");
        assert_eq!(rows.len(),1);
        assert_eq!(rows[0].title,"Example");
        assert_ne!(rows[0].key,id(&["","Example","","https://media.example.org/two.mp4"]));
    }
}
