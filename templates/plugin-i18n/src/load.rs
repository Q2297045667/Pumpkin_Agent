//! 仅在安装和显式重载时访问文件系统。
use crate::{
    Catalog, Color, Pack, Template,
    files::{self, ENGLISH, MAX_PACKS, MAX_TOTAL_BYTES, read_file},
};
use serde::{
    Deserialize,
    de::{self, Deserializer, MapAccess, Visitor},
};
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::Write,
    path::Path,
};

include!(concat!(env!("OUT_DIR"), "/packs.rs"));
const DEFAULT_RULES: &str = include_str!("../lang/fallbacks.toml");
const MAX_TEMPLATE_BYTES: usize = 16 * 1024 * 1024;
const MAX_KEY_BYTES: usize = 128;
const MAX_PREFIX_BYTES: usize = 128;
const MAX_KEYS: usize = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rules {
    pub default: String,
    #[serde(default = "follow_client")]
    pub client_language: bool,
    #[serde(default)]
    pub families: HashMap<String, String>,
    #[serde(default)]
    prefix: String,
    #[serde(default)]
    colors: HashMap<String, String>,
}

/// 未设置 client_language 时保留按玩家语言显示的行为。
fn follow_client() -> bool {
    true
}

impl Rules {
    /// 配置只引用实际存在的文件，映射只执行一次，不能形成递归。
    fn parse(text: &str, available: impl Fn(&str) -> bool) -> Result<Self, String> {
        let target = |value: &str| {
            let name = files::locale(value)?;
            available(&name)
                .then_some(name)
                .ok_or_else(|| format!("missing language pack {value:?}"))
        };
        let mut rules: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        rules.default = target(&rules.default)?;
        for (family, value) in std::mem::take(&mut rules.families) {
            let family = files::locale(&family)?;
            if family.contains('_')
                || rules
                    .families
                    .insert(family.clone(), target(&value)?)
                    .is_some()
            {
                return Err(format!("invalid or duplicate language family {family:?}"));
            }
        }
        if rules.prefix.len() > MAX_PREFIX_BYTES {
            return Err(format!("prefix exceeds {MAX_PREFIX_BYTES} bytes"));
        }
        if text != DEFAULT_RULES {
            let defaults: Self = toml::from_str(DEFAULT_RULES).map_err(|e| e.to_string())?;
            for (name, code) in defaults.colors {
                rules.colors.entry(name).or_insert(code);
            }
        }
        for (name, code) in &rules.colors {
            if Color::parse(code).is_none() {
                return Err(format!("invalid color {name:?}, expected 0-f or #RRGGBB"));
            }
        }
        Ok(rules)
    }
}

/// 直接遍历 JSON 键值对，避免 Map 反序列化静默覆盖重复键。
struct Messages;

impl<'de> Visitor<'de> for Messages {
    type Value = HashMap<String, String>;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a JSON object of string translations")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut input: M) -> Result<Self::Value, M::Error> {
        let mut result = HashMap::new();
        while let Some((mut key, value)) = input.next_entry::<String, String>()? {
            if key.is_empty()
                || key.len() > MAX_KEY_BYTES
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-:".contains(&c))
            {
                return Err(de::Error::custom(format!("invalid message key {key:?}")));
            }
            if result.len() >= MAX_KEYS {
                return Err(de::Error::custom(format!("more than {MAX_KEYS} messages")));
            }
            key.make_ascii_lowercase();
            match result.entry(key) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(value);
                }
                std::collections::hash_map::Entry::Occupied(slot) => {
                    return Err(de::Error::custom(format!(
                        "duplicate message key {:?}",
                        slot.key()
                    )));
                }
            }
        }
        Ok(result)
    }
}

/// 内置英语约束同名外部英语条目，其余译文与合并后的英语核对。
fn merge(
    pack: &mut Pack,
    json: &str,
    rules: &Rules,
    english: Option<&Pack>,
    budget: &mut usize,
) -> Result<(), String> {
    let mut input = serde_json::Deserializer::from_str(json);
    let messages = input.deserialize_map(Messages).map_err(|e| e.to_string())?;
    input.end().map_err(|e| e.to_string())?;
    for (key, text) in messages {
        let message = Template::compile(text, &rules.prefix, &rules.colors)
            .map_err(|e| format!("{key}: {e}"))?;
        if let Some(reference) = english.unwrap_or(pack).get(&key)
            && reference.names() != message.names()
        {
            return Err(format!(
                "{key}: expected placeholders {:?}, found {:?}",
                reference.names(),
                message.names()
            ));
        }
        if let Some(old) = pack.get(&key) {
            *budget += old.bytes();
        }
        *budget = budget
            .checked_sub(message.bytes())
            .ok_or_else(|| format!("{key}: compiled templates exceed 16 MiB"))?;
        pack.insert(key, message);
    }
    Ok(())
}

/// 仅首次安装时补文件，不覆盖已存在的同名文件。
fn create(path: &Path, contents: &str) -> Result<(), String> {
    File::create_new(path)
        .and_then(|mut f| f.write_all(contents.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// 先组装完整的新表。文件删除后保留内置项，已删除的自定义键不会残留。
pub(crate) fn read(dir: &Path, seed: bool) -> Result<Catalog, String> {
    if seed {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let files = files::discover(dir)?;
    let mut locales: BTreeMap<_, _> = files.keys().map(|name| (name.as_str(), None)).collect();
    for &(name, json) in BUNDLED {
        locales.insert(name, Some(json));
    }
    if locales.len() > MAX_PACKS {
        return Err(format!(
            "{}: more than {MAX_PACKS} language packs",
            dir.display()
        ));
    }
    let config = dir.join("fallbacks.toml");
    let has_config = config
        .try_exists()
        .map_err(|e| format!("{}: {e}", config.display()))?;
    let mut remaining = MAX_TOTAL_BYTES;
    // 补写文件也要计入预算，否则首次安装可能生成无法重载的目录。
    if seed {
        let missing = BUNDLED
            .iter()
            .filter(|(name, _)| !files.contains_key(*name))
            .map(|(_, json)| json.len())
            .sum::<usize>();
        remaining -= missing;
        if !has_config {
            remaining -= DEFAULT_RULES.len();
        }
    }
    let text = if has_config {
        read_file(&config, &mut remaining)?
    } else {
        DEFAULT_RULES.to_owned()
    };
    let rules = Rules::parse(&text, |name| locales.contains_key(name))
        .map_err(|e| format!("{}: {e}", config.display()))?;
    let mut packs = HashMap::new();
    // 先合并英语，其他文件的占位符校验不受目录遍历顺序影响。
    let mut budget = MAX_TEMPLATE_BYTES;
    let english = locales.remove_entry(ENGLISH).ok_or("missing en_us")?;
    for (name, bundled_text) in std::iter::once(english).chain(locales) {
        let mut pack = Pack::new();
        if let Some(json) = bundled_text {
            merge(&mut pack, json, &rules, packs.get(ENGLISH), &mut budget)
                .map_err(|e| format!("bundled {name}.json: {e}"))?;
        }
        if let Some(path) = files.get(name) {
            let json = read_file(path, &mut remaining)?;
            if Some(json.as_str()) != bundled_text {
                merge(&mut pack, &json, &rules, packs.get(ENGLISH), &mut budget)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        packs.insert(name.to_owned(), pack);
    }
    if seed {
        for &(name, json) in BUNDLED {
            if !files.contains_key(name) {
                create(&dir.join(format!("{name}.json")), json)?;
            }
        }
        if !has_config {
            create(&config, DEFAULT_RULES)?;
        }
    }
    Ok(Catalog { packs, rules })
}
