//! 构建和运行时共用同一套语言文件名规则。
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

pub const ENGLISH: &str = "en_us";
pub const MAX_PACKS: usize = 256;
pub const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_FILE_BYTES: usize = 256 * 1024;

/// 常见的小写下划线形式直接借用原字符串。
pub fn normalize(name: &str) -> Cow<'_, str> {
    if name.bytes().any(|c| c == b'-' || c.is_ascii_uppercase()) {
        let mut canonical = name.replace('-', "_");
        canonical.make_ascii_lowercase();
        Cow::Owned(canonical)
    } else {
        Cow::Borrowed(name)
    }
}

/// 地区、语言族和文件名共用小写规范，禁止空段与路径字符。
pub fn locale(name: &str) -> Result<String, String> {
    let code = normalize(name);
    if !code
        .split('_')
        .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric()))
    {
        return Err(format!("invalid locale {name:?}"));
    }
    Ok(code.into_owned())
}

/// 排序后打包，拒绝 fr-CA.json 和 fr_ca.json 之类会相互覆盖的文件。
pub fn discover(dir: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let io_error = |e: std::io::Error| format!("{}: {e}", dir.display());
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        if !entry.file_type().map_err(io_error)?.is_file() {
            return Err(format!("{}: expected a regular file", path.display()));
        }
        let code = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let name = locale(code).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(first) = files.insert(name.clone(), path.clone()) {
            return Err(format!(
                "{} and {} both define {name}",
                first.display(),
                path.display()
            ));
        }
        if files.len() > MAX_PACKS {
            return Err(format!(
                "{}: more than {MAX_PACKS} language packs",
                dir.display()
            ));
        }
    }
    Ok(files)
}

/// 限制实际读取量，即使文件在读取期间变大也不能超出预算。
pub fn read_file(path: &Path, remaining: &mut usize) -> Result<String, String> {
    let mut text = String::new();
    File::open(path)
        .and_then(|f| f.take(MAX_FILE_BYTES as u64 + 1).read_to_string(&mut text))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if text.len() > MAX_FILE_BYTES {
        return Err(format!("{}: file exceeds 256 KiB", path.display()));
    }
    *remaining = remaining
        .checked_sub(text.len())
        .ok_or_else(|| format!("{}: language files exceed 8 MiB", path.display()))?;
    Ok(text)
}
