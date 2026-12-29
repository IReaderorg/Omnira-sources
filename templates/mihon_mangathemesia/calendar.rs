// SPDX-License-Identifier: Apache-2.0
// Normalize provider-specific calendar text before SDK conversion to Unix ms.
// Relative uploads require the actual Date header of the listing response.
fn upload_date(raw: &str, reference: Option<&str>, day_first: bool) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 128 { return None; }
    let calendar = |s: &str| utilities::dates(&[s], reference).ok()?.into_iter().next().flatten();
    if raw.contains('T') && raw.contains(':') { return calendar(raw); }
    if let Some((date, time)) = raw.split_once(' ')
        && date.len() == 10 && date.as_bytes().get(4) == Some(&b'-')
        && time.len() == 8 && time.contains(':') {
        return calendar(&format!("{date}T{time}Z"));
    }
    if let Some((time, date)) = raw.split_once(" - ") && time.len()==5 {
        let (date, offset) = date.split_once(' ')?;
        let mut fields = date.split('/');
        let (day,month,year) = (fields.next()?,fields.next()?,fields.next()?);
        if offset.len()==5 && offset.is_ascii() && offset.starts_with(['+','-']) {
            return calendar(&format!("{year}-{month}-{day}T{time}:00{}:{}",&offset[..3],&offset[3..]));
        }
        return None;
    }

    let lower=raw.to_lowercase();
    let fields:Vec<_>=lower.split(|c:char|c.is_whitespace() || matches!(c,'/'|'-'|','|'.'))
        .filter(|s|!s.is_empty() && *s!="de").collect();
    let [a,b,c]=fields.as_slice() else {return calendar(raw)};
    if a.len()==4 && a.bytes().all(|v|v.is_ascii_digit()) {
        return if SLUG=="goonscans" && raw.contains('.') {calendar(&format!("{a}-{c}-{b}"))}
            else {calendar(raw)};
    }
    if !c.bytes().all(|v|v.is_ascii_digit()) || c.len()!=4 {return calendar(raw);}
    if let (Ok(first),Ok(second)) = (a.parse::<u8>(), b.parse::<u8>()) {
        let (day,month) = if day_first {(first,second)} else {(second,first)};
        let date=calendar(&format!("{c}-{month:02}-{day:02}"))?;
        return if matches!(SLUG,"toptruyen"|"doctruyen3q"|"nettruyenviet") {
            date.checked_sub(7 * 3_600_000)
        } else { Some(date) };
    }
    let month = |word:&str| -> Option<u8> {
        Some(match word {
            "gennaio"|"enero"|"janeiro"|"janvier"|"januari"|"ocak"|"januar"=>1,
            "febbraio"|"febrero"|"fevereiro"|"février"|"februari"|"şubat"|"februar"=>2,
            "marzo"|"março"|"marco"|"mars"|"maret"|"mart"|"märz"=>3,
            "aprile"|"abril"|"avril"|"nisan"=>4,
            "maggio"|"mayo"|"maio"|"mai"|"mei"|"mayıs"=>5,
            "giugno"|"junio"|"junho"|"juin"|"juni"|"haziran"=>6,
            "luglio"|"julio"|"julho"|"juillet"|"juli"|"temmuz"=>7,
            "agosto"|"août"|"agustus"|"ağustos"=>8,
            "settembre"|"septiembre"|"setembro"|"septembre"|"eylül"=>9,
            "ottobre"|"octubre"|"outubro"|"octobre"|"oktober"|"ekim"=>10,
            "novembre"|"noviembre"|"novembro"|"kasım"=>11,
            "dicembre"|"diciembre"|"dezembro"|"décembre"|"desember"|"aralık"|"dezember"=>12,
            _=>return None,
        })
    };
    let (day,word)=if a.starts_with(|c:char|c.is_ascii_digit()) {(*a,*b)} else {(*b,*a)};
    let cleaned=day.trim_end_matches(char::is_alphabetic).parse::<u8>().ok()?;
    if let Some(n)=month(word) { calendar(&format!("{c}-{n:02}-{cleaned:02}")) }
    else { calendar(&format!("{cleaned} {word} {c}")) }
}
