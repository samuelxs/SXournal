//! Release selection is shared by desktop and the Android helper.
//! Only numeric versions and asset IDs can influence download URLs.
use serde::{Deserialize, Serialize};

pub const RELEASES: &str = "https://github.com/samuelxs/SXournal/releases";
pub const API: &str = "https://api.github.com/repos/samuelxs/SXournal/releases";
pub const MAX_PACKAGE: u64 = 128 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    published_at: Option<String>,
    body: Option<String>,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    id: u64,
    size: u64,
    digest: Option<String>,
    state: String,
}
#[derive(Serialize, Debug, Clone)]
pub struct Offer {
    pub tag: String,
    pub notes: String,
    pub url: String,
    pub asset: u64,
    pub size: u64,
    pub sha256: String,
}
pub fn android_json(offer: Option<Offer>) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&offer)
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let mut values = [0; 3];
    for value in &mut values {
        let part = parts.next()?;
        *value = part.parse().ok()?;
        if value.to_string() != part {
            return None;
        }
    }
    parts.next().is_none().then_some(values)
}

// Release authors can put a concise summary before the full changelog.
// Older releases fall back to their opening paragraphs.
fn summary(body: &str, platform: &str) -> String {
    let mut lines = Vec::new();
    for line in body.lines().map(str::trim) {
        if matches!(
            line,
            "## Full changelog" | "## Install" | "### Project and development"
        ) {
            break;
        }
        if line.is_empty() || line.starts_with("[Download ") {
            continue;
        }
        let other = match platform {
            "windows" => &["Ubuntu", "Android"][..],
            "linux" => &["Windows", "Android"][..],
            _ => &["Windows", "Ubuntu", "Windows and Ubuntu"][..],
        };
        if let Some(label) = line.strip_prefix("- **").and_then(|s| s.split_once("**"))
            && other.contains(&label.0)
        {
            continue;
        }
        let text = line
            .trim_start_matches('#')
            .trim()
            .replace("**", "")
            .replace('`', "");
        lines.push(text);
    }
    let text = lines.join("\n");
    if text.is_empty() {
        return "See the full release notes for details.".into();
    }
    if text.chars().count() > 1000 {
        format!("{}…", text.chars().take(1000).collect::<String>())
    } else {
        text
    }
}

pub fn select(data: &[u8], installed: &str, platform: &str) -> Result<Option<Offer>, &'static str> {
    let current = version(installed.trim_end_matches("-dev")).ok_or("Unknown installed version")?;
    let list: Vec<Release> = serde_json::from_slice(data).map_err(|_| "Invalid release feed")?;
    let mut newer: Vec<_> = list
        .iter()
        .filter_map(|r| {
            let v = version(r.tag_name.strip_prefix('v')?)?;
            (!r.draft
                && !r.prerelease
                && r.published_at.is_some()
                && (v > current || (v == current && installed.ends_with("-dev"))))
            .then_some((v, r))
        })
        .collect();
    newer.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    let Some((_, latest)) = newer.first() else {
        return Ok(None);
    };
    let tag = &latest.tag_name;
    let v = &tag[1..];
    let name = match platform {
        "windows" => format!("SXournal-{v}-x64.msi"),
        "linux" => format!("sxournal_{v}-1_amd64.deb"),
        "android" => format!("SXournal-{v}.apk"),
        _ => return Err("Unsupported platform"),
    };
    let asset = latest
        .assets
        .iter()
        .find(|a| {
            a.name == name
                && a.state == "uploaded"
                && a.id != 0
                && (1..=MAX_PACKAGE).contains(&a.size)
        })
        .ok_or("The latest installer is not available for this platform yet")?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Missing or invalid installer checksum")?
        .to_ascii_lowercase();
    let mut notes = String::new();
    for (_, release) in newer {
        let body = release.body.as_deref().unwrap_or("").trim();
        if body.is_empty() {
            return Err("Release notes missing. Review the release manually");
        }
        notes.push_str(&release.tag_name);
        notes.push('\n');
        notes.push_str(&summary(body, platform));
        notes.push_str("\n\n");
    }
    Ok(Some(Offer {
        tag: tag.clone(),
        notes,
        url: format!("{RELEASES}/tag/{tag}"),
        asset: asset.id,
        size: asset.size,
        sha256,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn relevant_notes_only() {
        let body = "Better ink\n- **Windows** new installer\n- **Android** gestures\n## Full changelog\nMore details";
        assert_eq!(summary(body, "android"), "Better ink\n- Android gestures");
        assert_eq!(summary(body, "linux"), "Better ink");
        assert_eq!(
            summary(body, "windows"),
            "Better ink\n- Windows new installer"
        );
    }
    fn release(v: &str) -> serde_json::Value {
        json!({"tag_name":format!("v{v}"),"draft":false,"prerelease":false,"published_at":"2026-12-24",
        "body":format!("Changes in {v}"),"assets":[
            {"name":format!("SXournal-{v}-x64.msi"),"id":1,"digest":format!("sha256:{}","a".repeat(64)),"state":"uploaded","size":3},
            {"name":format!("SXournal-{v}.apk"),"id":2,"digest":format!("sha256:{}","a".repeat(64)),"state":"uploaded","size":3},
            {"name":format!("sxournal_{v}-1_amd64.deb"),"id":3,"digest":format!("sha256:{}","a".repeat(64)),"state":"uploaded","size":3}]})
    }
    #[test]
    fn stable_only_all_platforms_and_skipped_releases() {
        let mut feed = json!([
            release("0.2.0"),
            release("0.1.0"),
            release("0.10.0"),
            release("1.0.0"),
            release("2.0.0"),
            release("4.0.0-beta"),
            release("5.0.0")
        ]);
        feed[3]["draft"] = json!(true);
        feed[4]["prerelease"] = json!(true);
        feed[6]["published_at"] = json!(null);
        let feed = feed.to_string();
        for (os, id) in [("windows", 1), ("android", 2), ("linux", 3)] {
            let offer = select(feed.as_bytes(), "0.1.0", os).unwrap().unwrap();
            assert_eq!(offer.tag, "v0.10.0");
            assert_eq!(offer.asset, id);
            assert_eq!(
                offer.notes,
                "v0.10.0\nChanges in 0.10.0\n\nv0.2.0\nChanges in 0.2.0\n\n"
            );
            assert!(select(feed.as_bytes(), "0.10.0", os).unwrap().is_none());
            assert!(select(feed.as_bytes(), "0.10.0-dev", os).unwrap().is_some());
        }
    }
    #[test]
    fn fail_closed() {
        let original = json!([release("1.0.0")]);
        for field in ["size", "digest", "name", "state", "id"] {
            let mut f = original.clone();
            f[0]["assets"][0][field] = if field == "size" || field == "id" {
                json!(0)
            } else {
                json!("bad")
            };
            assert!(select(f.to_string().as_bytes(), "0.1.0", "windows").is_err());
        }
        assert!(select(b"[", "0.1.0", "linux").is_err());
    }
}
