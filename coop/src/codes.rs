//! Short room codes and links (rusttd6.com/join/<code>, a page of the GitHub Pages site): the host
//! lists its invite with the room code service (the Cloudflare Worker in web/rooms, at its own
//! workers.dev address) and gets a short code; joining by code looks the invite up there. The invite stays the secret that lets players in: a code only stands in for
//! it while the room waits for players. Codes expire on their own and are taken down when the match
//! starts or the room closes. Without the service (offline, or not set up) rooms show the long code.
use std::{sync::Arc,time::Duration};

/// Characters a code is made of: no 0/O, 1/I lookalikes.
const ALPHABET:&[u8]=b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
pub const CODE_LEN:usize=8;
/// The website, whose /join?<code> page opens the game into a room (website/public/join.html).
const SITE:&str="https://rusttd6.com";
/// The room code service's address (web/rooms, once deployed); empty: rooms show the long invite.
const SERVICE:&str="https://rusttd6-rooms.thetrueblue27.workers.dev";

/// The room code service (RRBTD6_ROOM_SERVICE overrides it for testing, https or a local address).
pub fn service()->Option<String>{
    std::env::var("RRBTD6_ROOM_SERVICE").ok()
        .filter(|s|s.starts_with("https://")||s.starts_with("http://127.0.0.1:")||s.starts_with("http://localhost:"))
        .or_else(||(!SERVICE.is_empty()).then(||SERVICE.to_owned()))
        .map(|s|s.trim_end_matches('/').to_owned())
}
fn api()->Result<String,String>{service().ok_or_else(||"Room codes aren't available yet. Paste the host's full invite code instead.".to_owned())}
/// A typed or linked room code, normalized (case, spaces and dashes don't matter), if it is one.
pub fn normalize(text:&str)->Option<String>{
    let t=text.trim();
    let t=t.strip_prefix("rrbtd6://join/").or_else(||t.find("/join?").map(|i|&t[i+6..])).or_else(||t.find("/join/").map(|i|&t[i+6..])).unwrap_or(t);
    let code:String=t.trim_end_matches('/').chars().filter(|c|!matches!(c,' '|'-')).map(|c|c.to_ascii_uppercase()).collect();
    (code.len()==CODE_LEN&&code.bytes().all(|b|ALPHABET.contains(&b))).then_some(code)
}
/// A code as shown: two groups of four.
pub fn display(code:&str)->String{if code.len()==CODE_LEN&&code.is_ascii(){format!("{}-{}",&code[..4],&code[4..])}else{code.to_owned()}}
/// The link that opens the game into the room (the site's join page only opens the game; its
/// social embed says "Join my game on RustTD6!").
pub fn link(code:&str)->String{format!("{SITE}/join?{code}")}

fn client()->Result<reqwest::Client,String>{
    let roots=rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls=rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions().map_err(|e|e.to_string())?
        .with_root_certificates(roots).with_no_client_auth();
    reqwest::Client::builder().tls_backend_preconfigured(tls).timeout(Duration::from_secs(8)).user_agent("RustTD6")
        .redirect(reqwest::redirect::Policy::none()).build().map_err(|_|"Could not start the room code lookup".to_owned())
}
async fn json(response:reqwest::Response)->Result<serde_json::Value,String>{
    let body=response.bytes().await.map_err(|_|"The room code service didn't answer".to_owned())?;
    if body.len()>4096{return Err("Invalid room code service answer".into());}
    serde_json::from_slice(&body).map_err(|_|"Invalid room code service answer".into())
}

/// A listed room: its code, and the secret that takes it down.
pub(crate) struct Listing{pub code:String,secret:String}
/// Lists a room's invite for a short code.
pub(crate) async fn list(invite:&str)->Result<Listing,String>{
    let body=serde_json::to_vec(&serde_json::json!({"invite":invite})).map_err(|e|e.to_string())?;
    let response=client()?.post(format!("{}/api/rooms",api()?)).header("content-type","application/json").body(body)
        .send().await.map_err(|_|"The room code service couldn't be reached".to_owned())?;
    if !response.status().is_success(){return Err(format!("The room code service refused the room ({})",response.status().as_u16()));}
    let v=json(response).await?;
    let code=v["code"].as_str().and_then(normalize).ok_or("Invalid room code service answer")?;
    let secret=v["secret"].as_str().filter(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())).ok_or("Invalid room code service answer")?;
    Ok(Listing{code,secret:secret.to_owned()})
}
/// The invite a room code stands for.
pub(crate) async fn lookup(code:&str)->Result<String,String>{
    let response=client()?.get(format!("{}/api/rooms/{code}",api()?)).send().await
        .map_err(|_|"The room code service couldn't be reached. Paste the host's full invite code instead.".to_owned())?;
    match response.status().as_u16(){
        200=>{},
        404=>return Err("That room code wasn't found. Check it, or ask the host for a new one.".into()),
        429=>return Err("Too many room code tries. Wait a minute and try again.".into()),
        n=>return Err(format!("The room code service had a problem ({n})")),
    }
    let v=json(response).await?;
    v["invite"].as_str().filter(|s|s.len()<=160).map(str::to_owned).ok_or("Invalid room code service answer".into())
}
/// Takes a listed room down (the match started, or the room closed).
pub(crate) async fn unlist(listing:&Listing){
    if let (Ok(c),Ok(api))=(client(),api()){
        let _=tokio::time::timeout(Duration::from_secs(4),c.delete(format!("{api}/api/rooms/{}",listing.code)).bearer_auth(&listing.secret).send()).await;
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn codes_are_read_however_they_are_typed_or_linked(){
        for text in ["K7QPM3XD","k7qp-m3xd"," K7QP M3XD ","rrbtd6://join/K7QPM3XD","https://rusttd6.com/join/k7qpm3xd/","https://rusttd6.com/join?K7QP-M3XD"]{assert_eq!(normalize(text).as_deref(),Some("K7QPM3XD"),"{text}");}
        for text in ["K7QPM3X","K7QPM3XDD","K7QPM3X0","RR1-abc-def","",&format!("rrbtd6://join/{}","A".repeat(200))]{assert_eq!(normalize(text),None,"{text}");}
        assert_eq!(display("K7QPM3XD"),"K7QP-M3XD");
        // Eight bytes that aren't eight ASCII letters: shown as is (slicing split a character).
        assert_eq!(display("ÄÄÄÄ"),"ÄÄÄÄ");
    }
}

/// One plain HTTPS GET's answer: the status, its ETag, and the body (2xx only).
#[derive(Clone,Debug,PartialEq)]
pub struct Fetched{pub status:u16,pub etag:Option<String>,pub body:Vec<u8>}
/// One HTTPS GET, blocking: no redirects, no cookies, no credentials, a generic User-Agent, an
/// optional If-None-Match. Every status is returned (the caller words 304 / 404 itself); the body
/// of a 2xx is read up to `max` bytes. Used by the Mods screen's Community tab (community_mods.rs).
pub fn https_fetch(url:&str,max:u64,if_none_match:Option<&str>,timeout:Duration)->Result<Fetched,String>{
    if !url.starts_with("https://"){return Err("Only https downloads".into());}
    let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e|e.to_string())?;
    rt.block_on(async{
        let roots=rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls=rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions().map_err(|e|e.to_string())?
            .with_root_certificates(roots).with_no_client_auth();
        let client=reqwest::Client::builder().tls_backend_preconfigured(tls).timeout(timeout).user_agent("RustTD6")
            .redirect(reqwest::redirect::Policy::none()).build().map_err(|_|"Could not start the download".to_owned())?;
        let mut request=client.get(url);
        if let Some(tag)=if_none_match.filter(|t|t.len()<=256&&t.bytes().all(|b|(b' '..0x7f).contains(&b))){request=request.header("If-None-Match",tag);}
        let mut response=request.send().await.map_err(|e|if e.is_timeout(){"timed out".to_owned()}else{"unreachable".to_owned()})?;
        let status=response.status().as_u16();
        let etag=response.headers().get("etag").and_then(|v|v.to_str().ok()).filter(|t|t.len()<=256).map(str::to_owned);
        let mut body=Vec::new();
        if response.status().is_success(){
            if response.content_length().is_some_and(|n|n>max){return Err("too big".into());}
            while let Some(chunk)=response.chunk().await.map_err(|_|"cut off".to_owned())?{
                body.extend_from_slice(&chunk);
                if body.len() as u64>max{return Err("too big".into());}
            }
        }
        Ok(Fetched{status,etag,body})
    })
}

/// A small HTTPS download (the mod catalogue: index, art, zips), blocking, at most `max` bytes.
/// Only https; redirects followed only to https (GitHub release downloads redirect), up to 5.
pub fn https_get(url:&str,max:u64)->Result<Vec<u8>,String>{
    if !url.starts_with("https://"){return Err("Only https downloads".into());}
    let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e|e.to_string())?;
    rt.block_on(async{
        let roots=rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls=rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions().map_err(|e|e.to_string())?
            .with_root_certificates(roots).with_no_client_auth();
        let client=reqwest::Client::builder().tls_backend_preconfigured(tls).timeout(Duration::from_secs(30)).user_agent("RustTD6")
            .redirect(reqwest::redirect::Policy::custom(|a|if a.previous().len()>=5||a.url().scheme()!="https"{a.stop()}else{a.follow()}))
            .build().map_err(|_|"Could not start the download".to_owned())?;
        let mut response=client.get(url).send().await.map_err(|_|"The download couldn't be reached".to_owned())?;
        if !response.status().is_success(){return Err(format!("The download failed ({})",response.status().as_u16()));}
        if response.content_length().is_some_and(|n|n>max){return Err("The download is too big".into());}
        let mut out=Vec::new();
        while let Some(chunk)=response.chunk().await.map_err(|_|"The download was cut off".to_owned())?{
            out.extend_from_slice(&chunk);
            if out.len() as u64>max{return Err("The download is too big".into());}
        }
        Ok(out)
    })
}
