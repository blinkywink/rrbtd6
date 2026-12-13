//! The Content Browser's Maps tab before the community maps index is published: Ninja Kiwi's
//! public Open Data lists (data.ninjakiwi.com/btd6/maps/filter/{newest,trending,mostLiked}, 25
//! maps a page, no account), one request at a time about a second apart, kept for the session.
//! The lists carry a map's name, code and date only (no plays or likes).
use crate::community_index::Item;
use std::{collections::HashMap, sync::mpsc, time::{Duration, Instant}};

const GAP: Duration = Duration::from_secs(1);
const MAX_BODY: u64 = 1 << 20;

/// The Open Data filter for one of the browser's sorts (community_index::SORTS).
pub fn filter(sort: &str) -> &'static str {
    match sort { "plays" => "trending", "upvotes" => "mostLiked", _ => "newest" }
}

/// One answer's maps and whether another page follows.
pub fn parse_page(body: &[u8]) -> Result<(Vec<Item>, bool), String> {
    let v: serde_json::Value = serde_json::from_slice(body).map_err(|_| "not Open Data".to_owned())?;
    if v["success"].as_bool() != Some(true) { return Err("Open Data said no".into()); }
    let items = v["body"].as_array().ok_or("no maps in the answer")?.iter().filter_map(|m| {
        let id = m["id"].as_str().filter(|i| crate::community_index::Kind::Maps.valid_id(i))?;
        Some(Item { author: String::new(), id: id.to_owned(), name: m["name"].as_str().unwrap_or(id).chars().take(80).collect(), map: String::new(),
            creator: m["creator"].as_str().filter(|s| s.len() <= 180).unwrap_or_default().to_owned(),
            created: String::new(), plays: 0, upvotes: 0 })
    }).collect();
    Ok((items, v["next"].is_string()))
}

#[derive(Default)]
struct Sorted { items: Vec<Item>, pages: u32, more: bool, error: Option<String> }

pub struct Lists {
    sorts: HashMap<&'static str, Sorted>,
    busy: Option<&'static str>,
    tx: mpsc::Sender<(&'static str, Result<(Vec<Item>, bool), String>)>,
    rx: mpsc::Receiver<(&'static str, Result<(Vec<Item>, bool), String>)>,
    last: Option<Instant>,
}
impl Default for Lists {
    fn default() -> Self { let (tx, rx) = mpsc::channel(); Self { sorts: HashMap::new(), busy: None, tx, rx, last: None } }
}
impl Lists {
    pub fn rows(&self, sort: &str) -> &[Item] { self.sorts.get(filter(sort)).map_or(&[], |s| &s.items) }
    pub fn more(&self, sort: &str) -> bool { self.sorts.get(filter(sort)).is_none_or(|s| s.more && s.error.is_none()) }
    pub fn error(&self, sort: &str) -> Option<&str> { self.sorts.get(filter(sort)).and_then(|s| s.error.as_deref()) }
    pub fn pending(&self) -> bool { self.busy.is_some() }
    /// Forget everything (Refresh).
    pub fn reset(&mut self) { self.sorts.clear(); }
    /// An answer landed? True then (repaint).
    pub fn poll(&mut self) -> bool {
        let mut landed = false;
        while let Ok((key, r)) = self.rx.try_recv() {
            self.busy = None; landed = true;
            let s = self.sorts.entry(key).or_default();
            match r {
                Ok((items, more)) => { for i in items { if !s.items.iter().any(|x| x.id == i.id) { s.items.push(i); } } s.pages += 1; s.more = more; s.error = None; }
                Err(e) => s.error = Some(e),
            }
        }
        landed
    }
    /// Asks for the next page of `sort` while fewer than `want` maps are loaded.
    pub fn ensure(&mut self, sort: &str, want: usize) {
        let key = filter(sort);
        if self.busy.is_some() || self.last.is_some_and(|t| t.elapsed() < GAP) { return; }
        let s = self.sorts.entry(key).or_default();
        if s.error.is_some() || s.items.len() >= want || (s.pages > 0 && !s.more) { return; }
        let url = format!("https://data.ninjakiwi.com/btd6/maps/filter/{key}?page={}", s.pages + 1);
        self.busy = Some(key); self.last = Some(Instant::now());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = rrbtd6_coop::codes::https_get(&url, MAX_BODY).and_then(|b| parse_page(&b));
            let _ = tx.send((key, r));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_of_open_data_maps_parses() {
        let body = br#"{"error":null,"success":true,"body":[{"name":"A Map","id":"ZFVOUGE"},{"name":"bad","id":"a/b"}],"next":"https://x/?page=2"}"#;
        let (items, more) = parse_page(body).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].id.as_str(), items[0].name.as_str(), more), ("ZFVOUGE", "A Map", true));
        assert!(parse_page(br#"{"success":false}"#).is_err());
        assert_eq!(filter("plays"), "trending");
    }
}
