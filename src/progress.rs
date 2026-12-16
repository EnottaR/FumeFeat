use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use chrono::Datelike;

use crate::kv::KeyValue;
use crate::schema;

#[derive(Debug, Default)]
pub struct Info {
    pub achievements: Option<(u32, u32)>,
    pub minutes: Option<u32>,
    pub years: BTreeMap<i32, u32>,
}

impl Info {
    pub fn completed(&self) -> bool {
        self.achievements.is_some_and(|(unlocked, total)| total > 0 && unlocked == total)
    }

    pub fn percent(&self) -> Option<u32> {
        self.achievements.filter(|a| a.1 > 0).map(|(unlocked, total)| unlocked * 100 / total)
    }
}

pub fn spawn(steam_dir: PathBuf, steam_id: u64, ids: Vec<u32>) -> Receiver<(u32, Info)> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let account = steam_id as u32;
        let config = steam_dir.join("userdata").join(account.to_string()).join("config").join("localconfig.vdf");
        let playtimes = std::fs::read(config).ok().and_then(|d| playtimes(&String::from_utf8_lossy(&d)));
        for id in ids {
            let (achievements, years) = achievements(&steam_dir, account, id).unzip();
            let info = Info {
                achievements,
                minutes: playtimes.as_ref().map(|p| p.get(&id).copied().unwrap_or(0)),
                years: years.unwrap_or_default(),
            };
            if tx.send((id, info)).is_err() {
                return;
            }
        }
    });
    rx
}

fn achievements(steam_dir: &Path, account: u32, id: u32) -> Option<((u32, u32), BTreeMap<i32, u32>)> {
    let schema_path = schema::schema_path(steam_dir, id);
    let user_path = schema_path.with_file_name(format!("UserGameStats_{account}_{id}.bin"));
    let schema = KeyValue::parse(&std::fs::read(schema_path).ok()?).ok()?;
    let user = KeyValue::parse(&std::fs::read(user_path).ok()?).ok()?;
    let user = user.get("cache");
    Some((count(schema.get(&id.to_string()).get("stats"), user), years(user)))
}

fn years(user: &KeyValue) -> BTreeMap<i32, u32> {
    let mut years = BTreeMap::new();
    for time in user.children().iter().flat_map(|stat| stat.get("AchievementTimes").children()) {
        let unix = time.as_i32(0) as u32;
        if let Some(date) = chrono::DateTime::from_timestamp(unix.into(), 0).filter(|_| unix > 0) {
            *years.entry(date.with_timezone(&chrono::Local).year()).or_default() += 1;
        }
    }
    years
}

fn count(schema_stats: &KeyValue, user: &KeyValue) -> (u32, u32) {
    let (mut unlocked, mut total) = (0, 0);
    for stat in schema_stats.children() {
        let mask = user.get(&stat.name).get("data").as_i32(0) as u32;
        for bit in stat.get("bits").children() {
            total += 1;
            let set = bit.name.parse::<u32>().ok().and_then(|b| mask.checked_shr(b)).is_some_and(|m| m & 1 == 1);
            unlocked += set as u32;
        }
    }
    (unlocked, total)
}

fn playtimes(text: &str) -> Option<HashMap<u32, u32>> {
    let root = KeyValue::parse_text(text)?;
    let apps = root.get("UserLocalConfigStore").get("Software").get("Valve").get("Steam").get("apps");
    let minutes = |app: &KeyValue| Some((app.name.parse().ok()?, app.get("Playtime").as_str()?.parse().ok()?));
    apps.valid().then(|| apps.children().iter().filter_map(minutes).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_bits() {
        let schema = KeyValue::parse_text(r#""1" { "bits" { "0" {} "1" {} "31" {} } } "2" { "type" "INT" } "3" { "bits" { "0" {} } }"#).unwrap();
        let user = KeyValue::parse_text(r#""1" { "data" "-2147483647" } "2" { "data" "7" }"#).unwrap();
        assert_eq!(count(&schema, &user), (2, 4));
    }

    #[test]
    fn counts_years() {
        let user = KeyValue::parse_text(r#""1" { "data" "7" "AchievementTimes" { "0" "1584978505" "1" "1582978505" "2" "1682118947" "3" "0" } } "2" { "data" "9" }"#).unwrap();
        assert_eq!(years(&user), BTreeMap::from([(2020, 2), (2023, 1)]));
    }

    #[test]
    fn completion() {
        let info = |achievements| Info { achievements, ..Default::default() };
        assert!(info(Some((3, 3))).completed());
        assert!(!info(Some((0, 0))).completed() && info(Some((0, 0))).percent().is_none());
        assert_eq!(info(Some((199, 200))).percent(), Some(99));
        assert!(!info(None).completed());
    }

    #[test]
    fn reads_playtimes() {
        let text = r#""UserLocalConfigStore" { "note" "a \"quoted\" { brace" "Software" { "valve" { "Steam" { "apps" {
            "10" { "LastPlayed" "1" "Playtime" "90" } "20" { "cloud" { } } } } } } }"#;
        assert_eq!(playtimes(text), Some(HashMap::from([(10, 90)])));
        assert_eq!(playtimes(&text[..text.len() - 1]), None);
        assert_eq!(playtimes("\"other\" { }"), None);
    }
}
