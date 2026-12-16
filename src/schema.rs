use std::path::Path;

use crate::kv::{KeyValue, Value};

#[derive(Debug, Clone)]
pub struct AchievementDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon_normal: String,
    pub icon_locked: String,
    pub hidden: bool,
    pub permission: i32,
}

#[derive(Debug, Default)]
pub struct Schema {
    pub achievements: Vec<AchievementDef>,
}

fn localized(kv: &KeyValue, language: &str, default: &str) -> String {
    if let Some(s) = kv.get(language).as_str().filter(|s| !s.is_empty()) {
        return s;
    }
    if language != "english"
        && let Some(s) = kv.get("english").as_str().filter(|s| !s.is_empty()) {
            return s;
        }
    if let Some(s) = kv.as_str().filter(|s| !s.is_empty()) {
        return s;
    }
    default.to_string()
}

fn stat_type(stat: &KeyValue) -> i32 {
    let type_node = stat.get("type");
    if let Value::String(s) = &type_node.value {
        let t = match s.to_ascii_lowercase().as_str() {
            "int" | "integer" => 1,
            "float" => 2,
            "avgrate" | "averagerate" => 3,
            "achievements" => 4,
            "groupachievements" => 5,
            _ => s.trim().parse().unwrap_or(0),
        };
        if t != 0 {
            return t;
        }
    }
    let type_int = stat.get("type_int");
    if type_int.valid() { type_int.as_i32(0) } else { type_node.as_i32(0) }
}

pub fn schema_path(steam_dir: &Path, app_id: u32) -> std::path::PathBuf {
    steam_dir.join("appcache").join("stats").join(format!("UserGameStatsSchema_{app_id}.bin"))
}

pub fn app_ids(data: &[u8]) -> Option<Vec<u32>> {
    let u32_at = |pos: usize| Some(u32::from_le_bytes(data.get(pos..pos + 4)?.try_into().ok()?));
    let mut pos = match u32_at(0)? {
        0x0756_4427 | 0x0756_4428 => 8,
        0x0756_4429 => 16,
        _ => return None,
    };
    let mut ids = Vec::new();
    loop {
        let id = u32_at(pos)?;
        if id == 0 {
            return Some(ids);
        }
        ids.push(id);
        pos += 8 + u32_at(pos + 4)? as usize;
    }
}

pub fn load(path: &Path, app_id: u32, language: &str) -> Result<Schema, String> {
    let data = std::fs::read(path).map_err(|e| tr!("could not read {}: {e}", "impossibile leggere {}: {e}", path.display()))?;
    parse(&data, app_id, language)
}

pub fn parse(data: &[u8], app_id: u32, language: &str) -> Result<Schema, String> {
    let root = KeyValue::parse(data).map_err(|e| tr!("invalid schema: {e}", "schema non valido: {e}"))?;
    let stats = root.get(&app_id.to_string()).get("stats");
    if !stats.valid() || stats.children().is_empty() {
        return Err(tr!("the schema contains no achievements", "lo schema non contiene achievement"));
    }

    let mut schema = Schema::default();
    for stat in stats.children() {
        if !stat.valid() {
            continue;
        }
        match stat_type(stat) {
            4 | 5 => {
                for bits in stat.children().iter().filter(|c| c.name.eq_ignore_ascii_case("bits")) {
                    for bit in bits.children() {
                        let id = bit.get("name").as_string("");
                        let display = bit.get("display");
                        schema.achievements.push(AchievementDef {
                            name: localized(display.get("name"), language, &id),
                            description: localized(display.get("desc"), language, ""),
                            icon_normal: display.get("icon").as_string(""),
                            icon_locked: display.get("icon_gray").as_string(""),
                            hidden: display.get("hidden").as_bool(false),
                            permission: bit.get("permission").as_i32(0),
                            id,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    Ok(schema)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv::{self, KeyValue as K, Value as V};

    fn node(name: &str, v: V) -> K {
        K { name: name.into(), value: v }
    }
    fn s(name: &str, v: &str) -> K {
        node(name, V::String(v.into()))
    }
    fn c(name: &str, ch: Vec<K>) -> K {
        node(name, V::Children(ch))
    }

    fn sample() -> Vec<u8> {
        let tree = vec![c(
            "480",
            vec![c(
                "stats",
                vec![
                    c(
                        "1",
                        vec![
                            node("type_int", V::Int32(1)),
                            s("name", "NumGames"),
                            s("incrementonly", "1"),
                            node("permission", V::Int32(2)),
                            c("display", vec![c("name", vec![s("english", "Games"), s("italian", "Partite")])]),
                        ],
                    ),
                    c(
                        "2",
                        vec![
                            s("type", "FLOAT"),
                            s("name", "MaxFeet"),
                            node("max", V::Float32(100.5)),
                        ],
                    ),
                    c(
                        "3",
                        vec![
                            s("type", "ACHIEVEMENTS"),
                            c(
                                "bits",
                                vec![c(
                                    "0",
                                    vec![
                                        s("name", "ACH_WIN_ONE_GAME"),
                                        node("permission", V::Int32(0)),
                                        c(
                                            "display",
                                            vec![
                                                c("name", vec![s("english", "Winner")]),
                                                c("desc", vec![s("english", "Win one game")]),
                                                s("hidden", "0"),
                                                s("icon", "abc.jpg"),
                                                s("icon_gray", "def.jpg"),
                                            ],
                                        ),
                                    ],
                                )],
                            ),
                        ],
                    ),
                ],
            )],
        )];
        let mut out = Vec::new();
        kv::write(&tree, &mut out);
        out
    }

    #[test]
    fn parses_schema() {
        let schema = parse(&sample(), 480, "italian").unwrap();
        assert_eq!(schema.achievements.len(), 1);
        let a = &schema.achievements[0];
        assert_eq!((a.id.as_str(), a.name.as_str(), a.description.as_str()), ("ACH_WIN_ONE_GAME", "Winner", "Win one game"));
        assert_eq!(a.icon_locked, "def.jpg");
    }

    #[test]
    fn rejects_truncated() {
        let data = sample();
        assert!(parse(&data[..data.len() - 3], 480, "english").is_err());
        let mut extra = data.clone();
        extra.push(0);
        assert!(parse(&extra, 480, "english").is_err());
    }

    #[test]
    fn appinfo_ids() {
        let file = |magic: u32, header: usize| {
            let mut d = magic.to_le_bytes().to_vec();
            d.resize(header, 0);
            for (id, size) in [(480u32, 3u32), (620, 0)] {
                d.extend(id.to_le_bytes());
                d.extend(size.to_le_bytes());
                d.resize(d.len() + size as usize, 0xAA);
            }
            d.extend([0; 4]);
            d
        };
        assert_eq!(app_ids(&file(0x0756_4428, 8)), Some(vec![480, 620]));
        let v29 = file(0x0756_4429, 16);
        assert_eq!(app_ids(&v29), Some(vec![480, 620]));
        assert_eq!(app_ids(&v29[..v29.len() - 1]), None);
        assert_eq!(app_ids(&file(0x1234, 8)), None);
    }

    #[test]
    fn wrong_app_id() {
        assert!(parse(&sample(), 999, "english").is_err());
    }
}
