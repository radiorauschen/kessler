//! The phones paired with this machine: a name, the day, and the secret each
//! signs its requests with. Kept in kessler's settings folder, readable by
//! this user alone, never in the abgleich folder.

use std::path::Path;

use super::{hex, unhex, Key};

/// The file in the settings folder.
const FILE: &str = "wlan-iphones.json";

#[derive(Debug, Clone, PartialEq)]
pub struct Phone {
    pub name: String,
    /// The day of the pairing, `2026-12-02`.
    pub since: String,
    pub secret: Key,
}

impl Phone {
    /// The day as people write it: `2.12.2026`.
    pub fn since_shown(&self) -> String {
        chrono::NaiveDate::parse_from_str(&self.since, "%Y-%m-%d").map_or_else(|_| self.since.clone(), |d| d.format("%-d.%-m.%Y").to_string())
    }
}

/// Today, as kept.
pub fn today() -> String {
    chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
}

/// The phones kept in `dir`; none if there is no file or it cannot be read.
pub fn load(dir: &Path) -> Vec<Phone> {
    let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else { return Vec::new() };
    let Some(json) = crate::json::Json::parse(&text) else { return Vec::new() };
    json.list("phones")
        .iter()
        .filter_map(|p| {
            let secret = p.text("secret").and_then(unhex).and_then(|s| Key::try_from(s).ok())?;
            Some(Phone { name: p.text("name")?.to_string(), since: p.text("since").unwrap_or_default().to_string(), secret })
        })
        .collect()
}

pub fn save(dir: &Path, phones: &[Phone]) -> Result<(), String> {
    let entries: Vec<String> = phones
        .iter()
        .map(|p| format!("{{\"name\":\"{}\",\"since\":\"{}\",\"secret\":\"{}\"}}", super::escape(&p.name), super::escape(&p.since), hex(&p.secret)))
        .collect();
    let text = format!("{{\"format\":1,\"phones\":[{}]}}\n", entries.join(","));
    super::identity::write_private(&dir.join(FILE), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_are_kept_and_read_back() {
        let dir = std::env::temp_dir().join(format!("kessler-phones-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(load(&dir).is_empty());
        let phones = vec![
            Phone { name: "küche \"oben\"".into(), since: "2026-12-02".into(), secret: [7; 32] },
            Phone { name: "iphone".into(), since: "2026-12-03".into(), secret: [8; 32] },
        ];
        save(&dir, &phones).unwrap();
        assert_eq!(load(&dir), phones);
        assert_eq!(phones[0].since_shown(), "2.12.2026");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
