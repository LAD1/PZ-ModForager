use serde_json::Value;
use std::{collections::HashSet, time::Duration};

const API: &str = "https://api.steampowered.com/ISteamRemoteStorage";

#[derive(Default)]
pub struct Output {
    pub workshop: Vec<String>,
    pub mods: Vec<String>,
    pub maps: Vec<String>,
    pub no_mod_id: Vec<String>,
    pub multi: Vec<(String, Vec<String>)>,
    pub errors: Vec<String>,
}

/// Accepts raw ID or workshop URL.
pub fn parse_id(input: &str) -> Option<String> {
    let s = input.trim();
    let part = s.split(['?', '&']).find_map(|p| p.strip_prefix("id=")).unwrap_or(s);
    let id: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!id.is_empty()).then_some(id)
}

fn post(method: &str, count_key: &str, ids: &[String]) -> Result<Value, String> {
    let mut form = vec![(count_key.to_string(), ids.len().to_string())];
    for (i, id) in ids.iter().enumerate() {
        form.push((format!("publishedfileids[{i}]"), id.clone()));
    }
    let form: Vec<(&str, &str)> = form.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    ureq::post(&format!("{API}/{method}/v1/"))
        .timeout(Duration::from_secs(30))
        .send_form(&form)
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())
}

/// Walks collection, nested ones too. Collection IDs never returned.
fn items(root: &str, fetch: &dyn Fn(&str) -> Result<Value, String>) -> Result<Vec<String>, String> {
    let mut seen = HashSet::from([root.to_string()]);
    let mut out = Vec::new();
    walk(root, fetch, &mut seen, &mut out)?;
    Ok(out)
}

fn walk(
    id: &str,
    fetch: &dyn Fn(&str) -> Result<Value, String>,
    seen: &mut HashSet<String>,
    out: &mut Vec<String>,
) -> Result<(), String> {
    let json = fetch(id)?;
    let col = &json["response"]["collectiondetails"][0];
    if col["result"].as_i64() != Some(1) {
        return Err(format!("Collection {id} not found. Public?"));
    }
    let mut kids = col["children"].as_array().cloned().unwrap_or_default();
    kids.sort_by_key(|k| k["sortorder"].as_i64().unwrap_or(0));
    for kid in kids {
        let Some(kid_id) = kid["publishedfileid"].as_str() else { continue };
        if !seen.insert(kid_id.to_string()) {
            continue;
        }
        if kid["filetype"].as_i64() == Some(2) {
            walk(kid_id, fetch, seen, out)?;
        } else {
            out.push(kid_id.to_string());
        }
    }
    Ok(())
}

fn strip(line: &str, open: char, close: char) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in line.chars() {
        if c == open {
            tag = true;
        } else if c == close {
            tag = false;
        } else if !tag {
            out.push(c);
        }
    }
    out
}

/// Handles "Mod ID: x", "* Mod_ID: x", "- ModID=x", "**Mod ID** x".
fn field(description: &str, key: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in description.lines() {
        let clean = strip(line, '[', ']').replace('*', "");
        let clean = clean.trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end();
        let lower = clean.to_ascii_lowercase().replace('_', " ");
        let Some(len) = [key.to_string(), key.replacen(' ', "", 1)]
            .iter()
            .find(|k| lower.starts_with(k.as_str()))
            .map(|k| k.len())
        else {
            continue;
        };
        let rest = &clean[len..];
        let value = rest.trim_start();
        let value = match value.strip_prefix([':', '=']) {
            Some(v) => v.trim(),
            // no separator: single word only, skips prose
            None if rest.starts_with(char::is_whitespace) && value.split_whitespace().count() == 1 => value,
            None => continue,
        };
        if !value.is_empty() && !found.iter().any(|f| f == value) {
            found.push(value.to_string());
        }
    }
    found
}

/// Title and description text from a workshop page.
fn parse_page(html: &str) -> (Option<String>, String) {
    let title = html
        .split_once("class=\"workshopItemTitle\">")
        .and_then(|(_, t)| t.split_once('<'))
        .map(|(t, _)| t.trim().to_string());
    let body = html.split_once("id=\"highlightContent\">").map_or("", |(_, b)| b);
    let body = body.split("<script").next().unwrap_or("");
    let mut text = body.to_string();
    for tag in ["<br", "<div", "</div", "<li", "</li", "</ul"] {
        text = text.replace(tag, &format!("\n{tag}"));
    }
    let text: Vec<String> = text.lines().map(|l| strip(l, '<', '>')).collect();
    (title, text.join("\n"))
}

fn page(id: &str) -> Option<(Option<String>, String)> {
    let html = ureq::get(&format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"))
        .timeout(Duration::from_secs(30))
        .call()
        .ok()?
        .into_string()
        .ok()?;
    Some(parse_page(&html))
}

/// Built-in list plus optional overrides.txt in the run folder.
fn overrides(id: &str) -> Vec<String> {
    let user = std::fs::read_to_string("overrides.txt").unwrap_or_default();
    let all = format!("{user}\n{}", include_str!("../overrides.txt"));
    all.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == id)
        .map(|(_, v)| v.split(',').map(|m| m.trim().to_string()).collect())
        .unwrap_or_default()
}

/// Splits on spaces, new lines and commas. Returns (IDs, bad entries).
fn parse_inputs(input: &str) -> (Vec<String>, Vec<String>) {
    let (mut ids, mut bad) = (Vec::new(), Vec::new());
    for part in input.split(|c: char| c.is_whitespace() || c == ',').filter(|p| !p.is_empty()) {
        match parse_id(part) {
            Some(id) if !ids.contains(&id) => ids.push(id),
            Some(_) => {}
            None => bad.push(format!("Bad ID or URL: {part}")),
        }
    }
    (ids, bad)
}

pub fn scrape(input: &str) -> Result<Output, String> {
    let (roots, errors) = parse_inputs(input);
    if roots.is_empty() {
        return Err("Paste at least one URL or ID".into());
    }
    let fetch = |id: &str| post("GetCollectionDetails", "collectioncount", &[id.to_string()]);
    let mut out = Output { errors, ..Default::default() };
    let mut seen = HashSet::new();
    let mut singles = Vec::new();
    for root in &roots {
        // not a collection? try it as a single mod
        let list = items(root, &fetch).unwrap_or_else(|e| {
            singles.push((root.clone(), e));
            vec![root.clone()]
        });
        out.workshop.extend(list.into_iter().filter(|id| seen.insert(id.clone())));
    }
    let mut with_mods = HashSet::new();
    for chunk in out.workshop.chunks(100) {
        let json = post("GetPublishedFileDetails", "itemcount", chunk)?;
        for file in json["response"]["publishedfiledetails"].as_array().into_iter().flatten() {
            let id = file["publishedfileid"].as_str().unwrap_or("?");
            let mut title = file["title"].as_str().map(str::to_string);
            let mut description = file["description"].as_str().unwrap_or("").to_string();
            // API blank or no Mod ID: read the mod page itself
            if title.is_none() || field(&description, "mod id").is_empty() {
                if let Some((page_title, text)) = page(id) {
                    title = title.or(page_title);
                    description = format!("{description}\n{text}");
                }
            }
            let label = format!("{} ({id})", title.as_deref().unwrap_or("unavailable"));
            for m in field(&description, "map folder") {
                if !out.maps.contains(&m) {
                    out.maps.push(m);
                }
            }
            let mut ids = field(&description, "mod id");
            if ids.is_empty() {
                ids = overrides(id);
            }
            if ids.is_empty() {
                out.no_mod_id.push(label);
            } else if ids.len() > 1 {
                out.multi.push((label, ids.clone()));
            }
            if !ids.is_empty() {
                with_mods.insert(id.to_string());
            }
            for m in ids {
                if !out.mods.contains(&m) {
                    out.mods.push(m);
                }
            }
        }
    }
    // singles with nothing found were probably private or bad collections
    for (id, error) in singles {
        if !with_mods.contains(&id) {
            out.workshop.retain(|w| w != &id);
            out.no_mod_id.retain(|l| !l.ends_with(&format!("({id})")));
            out.errors.push(error);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn excludes_collection_ids() {
        let fetch = |id: &str| {
            let kids = if id == "1" {
                json!([{"publishedfileid":"1","filetype":0},{"publishedfileid":"2","filetype":2},{"publishedfileid":"10","filetype":0}])
            } else {
                json!([{"publishedfileid":"11","filetype":0},{"publishedfileid":"10","filetype":0}])
            };
            Ok(json!({"response":{"collectiondetails":[{"result":1,"children":kids}]}}))
        };
        assert_eq!(items("1", &fetch).unwrap(), ["11", "10"]);
    }

    #[test]
    fn parses() {
        assert_eq!(parse_id("https://steamcommunity.com/sharedfiles/filedetails/?id=123&x=1").unwrap(), "123");
        assert_eq!(field("[b]Mod ID: Foo[/b]\r\nWorkshop ID: 5\nMod ID: Bar", "mod id"), ["Foo", "Bar"]);
        assert_eq!(field("Map Folder: Raven Creek", "map folder"), ["Raven Creek"]);
    }

    #[test]
    fn odd_formats() {
        for line in ["* Mod_ID: A", "- [b]Mod ID:[/b] A", "[*][b]Mod ID[/b] A", "- **Mod ID:** A", "ModID=A"] {
            assert_eq!(field(line, "mod id"), ["A"], "{line}");
        }
        assert!(field("Mod ID is listed below", "mod id").is_empty());
    }

    #[test]
    fn hidden_item_override() {
        assert_eq!(overrides("2844685624"), ["TryhonestyTiles"]);
    }

    #[test]
    fn many_inputs() {
        let (ids, bad) = parse_inputs("https://x/?id=1\r\n2, 1\n\nnope");
        assert_eq!(ids, ["1", "2"]);
        assert_eq!(bad.len(), 1);
    }

    #[test]
    fn reads_page() {
        let html = r#"<div class="workshopItemTitle">Tiles</div><div class="workshopItemDescription" id="highlightContent">Workshop ID: 1<br>Mod ID: T</div><script>"#;
        let (title, text) = parse_page(html);
        assert_eq!(title.as_deref(), Some("Tiles"));
        assert_eq!(field(&text, "mod id"), ["T"]);
    }
}
