#[path = "src/files.rs"]
mod files;

use std::{env, error::Error, fmt::Write, fs, path::Path};

/// 将模板内的语言文件嵌入插件，新增语言时由 Cargo 自动重新扫描。
fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=lang");
    println!("cargo::rerun-if-changed=src/files.rs");
    let packs = files::discover(Path::new("lang"))?;
    if !packs.contains_key(files::ENGLISH) {
        return Err("lang/en_us.json is required".into());
    }
    let mut source = String::from("const BUNDLED: &[(&str, &str)] = &[\n");
    let mut remaining = files::MAX_TOTAL_BYTES;
    files::read_file(Path::new("lang/fallbacks.toml"), &mut remaining)?;
    for (name, path) in packs {
        let json = files::read_file(&path, &mut remaining)?;
        writeln!(source, "    ({name:?}, {json:?}),")?;
    }
    source.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR")?).join("packs.rs"), source)?;
    Ok(())
}
