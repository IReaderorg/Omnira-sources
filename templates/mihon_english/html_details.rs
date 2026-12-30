// SPDX-License-Identifier: Apache-2.0
// Adapted from the corresponding Keiyoushi src/en providers, 79b9d048.
// See each guest's NOTICE. Match labels in text, not Jsoup-only pseudo selectors.

fn image_style(row:&Node,selector:&str)->Reply<Option<String>>{
    let Some(style)=text(row,selector)? else{return Ok(None)};
    let Some((_,tail))=style.split_once("url(") else{return Ok(None)};
    let Some((value,_))=tail.split_once(')') else{return Ok(None)};
    let value=value.trim().trim_matches(['\'','"']).trim();
    Ok((!value.is_empty()).then(||value.to_owned()))
}

// A srcset candidate URL can contain a comma (e.g. a data placeholder).
// Bound scanning, and only pass whole URLs to the same cover policy as img.
fn weeb_poster(base: &str, set: &str) -> Option<String> {
    let mut rest = set;
    let mut first = None;
    for _ in 0..16 {
        rest = rest.trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
        if rest.is_empty() {
            break;
        }
        let end = rest.find(|c: char| c.is_ascii_whitespace()).unwrap_or(rest.len());
        let (token, tail) = rest.split_at(end);
        let url = token.trim_end_matches(',');
        rest = if url.len() != token.len() {
            tail
        } else {
            tail.split_once(',').map_or("", |(_, next)| next)
        };
        if url.len() > 4096 {
            continue;
        }
        let Some(candidate) = cover(base, Some(url.to_owned())) else {
            continue;
        };
        let path = &candidate[origin(&candidate).ok()?.len()..];
        if path.contains("/normal/") {
            return Some(candidate);
        }
        first.get_or_insert(candidate);
    }
    let mut chosen = first?;
    // The single-thumbnail form uses a size path segment, never a hostname
    // or title substitution. Keep explicitly supplied responsive sizes.
    if !set.contains(',') {
        let start = origin(&chosen).ok()?.len();
        if let Some(offset) = chosen[start..].find("/small/") {
            let index = start + offset;
            chosen.replace_range(index..index + "/small/".len(), "/normal/");
            return cover(base, Some(chosen));
        }
    }
    Some(chosen)
}

fn card_cover(base:&str,row:&Node,selector:&str,detail:bool)->Reply<Option<String>>{
    if let Some((element, attrs)) = selector.split_once('@')
        && attrs.contains('|')
    {
        // Lazy fields can contain inline placeholders or temporary URLs.
        // Use the declared priority order, selecting the element only once.
        let Some(image) = node(row, element)? else { return Ok(None) };
        return Ok(attrs.split('|').find_map(|key| cover(base, image.attr(key))));
    }
    let raw=text(row,selector)?;
    if SLUG == "weebcentral" {
        if let Some(poster) = raw.as_deref().and_then(|set| weeb_poster(base, set)) {
            return Ok(Some(poster));
        }
        return Ok(cover(base, text(row, "img@src")?));
    }
    let image=match SLUG {
        "manhwa18" if raw.is_none()=>image_style(row,if detail{".series-cover .img-in-ratio@style"}else{".img-in-ratio@style"})?,
        "manhwa210"=>image_style(row,if detail{".cover-frame .cover@style"}else{".cover@style"})?,
        _=>raw
    };
    let mut url=cover(base,image.clone());
    if SLUG=="mangastash" && let Some(src)=url.as_mut() {
        let end=src.find('?').unwrap_or(src.len());
        if let Some(offset)=src[..end].find("/thumbnails/"){
            src.replace_range(offset..offset+"/thumbnails".len(),"");
            local(src)?;
        }
    }
    if url.is_none() && matches!(SLUG,"mangayi"|"manhwa18dash") && let Some(value)=image {
        let target=absolute(base,&value)?;
        let host=if SLUG=="mangayi"{"https://scp.keterfoundation.com"}else{"https://cdn.manhwa18dash.com"};
        if origin(&target)?==host && ORIGINS.contains(&host){url=Some(target);}
    }
    Ok(url)
}

fn labels(row:&Node,sel:&str)->Reply<Vec<String>>{
    Ok(row.select(sel)?.iter().map(|n|n.text().trim().to_string()).filter(|x|!x.is_empty()).collect())
}

fn joined(row:&Node,sel:&str,sep:&str)->Reply<Option<String>>{
    let items=labels(row,sel)?;
    Ok((!items.is_empty()).then(||items.join(sep)))
}

fn status_word(value:&str)->Option<String>{
    let lower=value.to_ascii_lowercase().replace(' ',"");
    ["Ongoing","Completed","Hiatus","On hold","Dropped","Canceled","Complete"].iter()
        .find(|s|lower.contains(&s.to_ascii_lowercase().replace(' ',""))).map(|s|s.to_string())
}

fn details_fields(doc:&Node,book:&mut BookDetails)->Reply<()>{
    match SLUG {
        "manhwa18"=>{
            for row in doc.select(".series-information .info-item")?{
                let label=text(&row,".info-name")?.unwrap_or_default().to_ascii_lowercase();
                if label.contains("author"){book.author=text(&row,".info-value")?;}
                if label.contains("genre"){book.genres=labels(&row,".info-value a")?;}
                if label.contains("status"){book.status=text(&row,".info-value")?.as_deref().and_then(status_word);}
            }
            if book.author.is_none(){book.author=text(doc,".fantrans-value a")?;}
        }
        "manhwa210"=>{
            for row in doc.select("div.mt-2:has(> span.text-gray-500)")? {
                let label=text(&row,"span.text-gray-500")?.unwrap_or_default();
                if label.contains("Artist"){book.author=joined(&row,"a",", ")?;}
                if label.contains("Genres"){book.genres=labels(&row,"a")?;}
                if label.contains("Status"){book.status=text(&row,"a")?.as_deref().and_then(status_word);}
            }
            for row in doc.select("div.py-4:has(> p.text-lg)")? {
                if text(&row,"p.text-lg")?.is_some_and(|s|s.contains("Plot")){
                    book.description=joined(&row,"p:not(.text-lg)","\n\n")?;
                    break;
                }
            }
        }
        "manhwa18dash"=>{
            book.author=book.author.take().filter(|s|s!="Unknown Author");
            book.status=labels(doc,"#mangaGenres span.tag")?.iter().find_map(|s|status_word(s));
        }
        "manhwalike"=>{
            book.author=book.author.take().map(|s|s.trim_start_matches("by ").trim().to_owned()).filter(|s|!s.is_empty());
            book.status=if node(doc,".mt-dhero__tags .mt-kind--ongoing")?.is_some(){Some("Ongoing".into())}
                else if node(doc,".mt-dhero__tags .mt-kind--end")?.is_some(){Some("Completed".into())}else{None};
        }
        "weebcentral"=>{
            let parts=doc.select("section[x-data] > section")?;
            let sidebar=parts.first().ok_or(INVALID)?;
            let body=parts.get(1).ok_or(INVALID)?;
            book.title=text(body,"h1")?.ok_or(INVALID)?;
            book.cover_url=card_cover(&book.key,sidebar,"source@srcset",true)?;
            for row in sidebar.select("ul > li:has(strong)")?{
                let label=text(&row,"strong")?.unwrap_or_default();
                if label.contains("Author"){book.author=joined(&row,"span > a",", ")?;}
                if label.contains("Status"){book.status=text(&row,"a")?.as_deref().and_then(status_word);}
                if label.contains("Tag") || label.contains("Type"){book.genres.extend(labels(&row,"a")?);}
            }
            for row in body.select("li:has(strong)")?{
                if text(&row,"strong")?.is_some_and(|s|s.contains("Description")){
                    book.description=text(&row,"p")?;
                    break;
                }
            }
        }
        "mangatown"=>{
            for row in doc.select("div.article_content li:has(b)")?{
                let label=text(&row,"b")?.unwrap_or_default().to_ascii_lowercase();
                if label.contains("author"){book.author=joined(&row,"a",", ")?;}
                if label.contains("genre"){book.genres=labels(&row,"a")?;}
                if label.contains("status"){book.status=status_word(&row.text());}
            }
            if doc.select("div.chapter_content")?.iter().any(|s|s.text().contains("has been licensed")){
                book.status=Some("Licensed".into());
            }
            book.description=book.description.take().map(|s|s.trim_end_matches("HIDE").trim().to_owned());
        }
        "mangademon"=>{
            for block in doc.select("div#manga-info-stats > div")?{
                let values=labels(&block,"li")?;
                let [label,value,..]=values.as_slice() else{continue};
                if label.contains("Author") && !value.to_ascii_lowercase().contains("updating"){book.author=Some(value.clone());}
                if label.contains("Status"){book.status=status_word(value);}
            }
        }
        "hentaihere"=>{
            let keys=labels(doc,"dl[aria-label=Details] dt")?;
            let values=labels(doc,"dl[aria-label=Details] dt + *")?;
            if keys.len()==values.len(){
                for (label,v) in keys.into_iter().zip(values){
                    if label.contains("Status"){book.status=status_word(&v);}
                    if label.contains("Artist") || (book.author.is_none() && label.contains("Author")){book.author=Some(v);}
                }
            }
        }
        "toondex"=>{
            let mut kind=None;
            for tr in doc.select("tr:has(td + td)")?{
                let cells=tr.select("td")?;
                let [label,value,..]=cells.as_slice() else{continue};
                match label.text().trim().trim_end_matches(':'){
                    "Authors"=>book.author=joined(value,"a",", ")?,
                    "Status"=>book.status=status_word(&value.text()),
                    "Genres"=>book.genres=labels(value,"a")?,
                    "Categories"=>kind=Some(value.text()),
                    _=>{}
                }
            }
            if let Some(s)=kind && !s.trim().is_empty(){book.genres.push(s);}
        }
        "zipcomic"=>{
            for row in doc.select(".block-content .col-md-9:has(> h1) > :has(strong)")?{
                match text(&row,"strong")?.as_deref(){
                    Some("Author:")=>book.author=joined(&row,"a",", ")?,
                    Some("Genre:")=>book.genres=labels(&row,"a")?,
                    Some("Status:")=>book.status=text(&row,"strong + *")?.as_deref().and_then(status_word),
                    _=>{}
                }
            }
        }
        "nuxscans"=>{
            for p in labels(doc,".post-details p")?{
                if let Some((_,v))=p.split_once("Author:"){book.author=Some(v.trim().to_owned());}
                if p.contains("Status:"){book.status=status_word(&p);}
            }
            let headings=labels(doc,".post-details h3")?;
            let paragraphs=labels(doc,".post-details h3 + p")?;
            if headings.len()==paragraphs.len(){
                book.description=headings.iter().zip(paragraphs).find_map(|(k,v)|k.contains("Synopsis").then_some(v));
            }
        }
        _=>{}
    }
    Ok(())
}

fn season_name(title:&str)->bool {
    let lower=title.to_ascii_lowercase();
    lower.match_indices('s').any(|(i,_)|{
        if lower[..i].ends_with(|c:char|c.is_alphanumeric() || c=='_'){return false;}
        let rest=lower[i..].strip_prefix("season").unwrap_or(&lower[i+1..]);
        rest.trim_start().starts_with(|c:char|c.is_ascii_digit())
    })
}

fn related_books(key:&str)->Reply<Vec<BookItem>>{
    let doc=series(key)?;
    let mut books=vec![];
    let mut push=|a:&Node,title:String,image:Option<String>|->Reply<()>{
        let Ok(target)=href(a,".",key) else{return Ok(())};
        if target!=key && !title.trim().is_empty() && books.len()<128 {
            books.push(BookItem{key:target,title,author:None,cover_url:cover(key,image)});
        }
        Ok(())
    };
    match SLUG{
        "mangacherri"=>{
            for card in doc.select(".cherri-related-manga article.manga-card")?{
                let Some(a)=node(&card,"h3 a")? else{continue};
                push(&a,a.text(),text(&card,"img@src")?)?;
            }
        }
        "mangastash"=>{
            for card in doc.select(".similar-series-grid a.series-card")?{
                let Some(title)=text(&card,"h3")? else{continue};
                push(&card,title,text(&card,"img@src")?)?;
            }
        }
        "manhwa18dash"=>{
            for a in doc.select("#recommendation-slider a.manga-card")?{
                let Some(title)=text(&a,".manga-title")? else{continue};
                push(&a,title,text(&a,"img@src")?)?;
            }
        }
        "manhwa210"=>{
            for group in doc.select(":has(> h5 > span):has(div.flex.gap-2)")?{
                if !text(&group,"h5 > span")?.is_some_and(|v|v.contains("You may like")){continue;}
                for row in group.select("div.flex.gap-2")?{
                    let Some(a)=node(&row,"a[href*='/manga/']")? else{continue};
                    push(&a,a.text(),image_style(&row,".cover-sm@style")?)?;
                }
            }
        }
        "weebcentral"=>{
            for li in doc.select("li:has(strong):has(li > a)")?{
                if !text(&li,"strong")?.is_some_and(|s|s.contains("Related Series")){continue;}
                for a in li.select("li > a")?{push(&a,a.text(),None)?;}
            }
            for section in doc.select("section:has(> h2 strong)")?{
                if !text(&section,"h2 strong")?.is_some_and(|s|s.contains("Recommendations")){continue;}
                for a in section.select("li.glide__slide > a")?{
                    let Some(title)=text(&a,"div.truncate")? else{continue};
                    push(&a,title,card_cover(key,&a,"source@srcset",false)?)?;
                }
            }
        }
        "toondex"=>{
            let headers=doc.select("h2:has(+ div)")?;
            let groups=doc.select("h2 + div")?;
            if headers.len()==groups.len(){
                for (h,group) in headers.iter().zip(groups) {
                    if !h.text().contains("You May Also Like"){continue;}
                    for a in group.select("a:has(h2.box-title)")?{
                        let Some(title)=text(&a,"h2")? else{continue};
                        push(&a,title,text(&a,"img@src")?)?;
                    }
                }
            }
        }
        _=>return Err(UNSUPPORTED.into())
    }
    Ok(books)
}
