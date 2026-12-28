//! 用真实文件覆盖插件安装、查询和重载路径。
#![cfg(not(target_family = "wasm"))]

use pumpkin_plugin_i18n::{Color, Languages, Part};
use std::{borrow::Cow, error::Error, fs, sync::Arc};

type Result = std::result::Result<(), Box<dyn Error>>;

/// 旧服只改一条译文时，同语种的新词条依然可用。
#[test]
fn install_keeps_existing_edits_and_read_only_never_seeds() -> Result {
    let data = tempfile::tempdir()?;
    let dir = data.path().join("lang");
    fs::create_dir(&dir)?;
    let custom = dir.join("ZH-cn.json");
    let edited = r#"{"command.ready":"欢迎 {name}"}"#;
    fs::write(&custom, edited)?;
    let readonly = Languages::read_only(data.path())?;
    assert_eq!(fs::read_dir(&dir)?.count(), 1);
    let catalog = Languages::install(data.path())?.snapshot();
    assert!(!dir.join("zh_cn.json").exists());
    assert_eq!(fs::read_to_string(custom)?, edited);
    let args = [("name", "Alex")];
    for snapshot in [readonly.snapshot(), catalog] {
        assert_eq!(
            snapshot.text(Some("zh_CN"), "Command.Ready", &args),
            "欢迎 Alex"
        );
        assert_eq!(
            snapshot.text(Some("zh-HK"), "command.denied", &[]),
            "你没有权限使用此命令。"
        );
        assert!(matches!(
            snapshot.text(None, "command.denied", &[]),
            Cow::Borrowed(_)
        ));
    }
    Ok(())
}

/// 同一地区的不同消息可能来自五种来源；规则切换和控制台使用同一份快照。
#[test]
fn resolves_each_key_independently_and_respects_server_policy() -> Result {
    let data = tempfile::tempdir()?;
    let languages = Languages::install(data.path())?;
    let dir = data.path().join("lang");
    let rules = dir.join("fallbacks.toml");
    fs::write(&rules, "default='es'\n[families]\nFR='fr-FR'")?;
    fs::write(dir.join("fr-CA.json"), r#"{"a":"local"}"#)?;
    fs::write(dir.join("fr.json"), r#"{"a":"generic","b":"generic"}"#)?;
    fs::write(dir.join("fr_fr.json"), r#"{"b":"family","c":"family"}"#)?;
    fs::write(dir.join("es.json"), r#"{"c":"server","d":"server"}"#)?;
    fs::write(dir.join("en_us.json"), r#"{"d":"english","e":"english"}"#)?;
    languages.reload()?;
    let snapshot = languages.snapshot();
    for (key, expected) in [
        ("a", "local"),
        ("b", "generic"),
        ("c", "family"),
        ("d", "server"),
        ("e", "english"),
        ("unknown", "unknown"),
    ] {
        assert_eq!(snapshot.text(Some("FR_ca"), key, &[]), expected);
    }
    assert_eq!(snapshot.text(None, "C", &[]), "server");
    assert_eq!(snapshot.text(None, "e", &[]), "english");
    fs::write(rules, "default='es'\nclient_language=false")?;
    languages.reload()?;
    assert_eq!(languages.snapshot().text(Some("fr_ca"), "c", &[]), "server");
    assert_eq!(snapshot.text(Some("fr_ca"), "c", &[]), "family");
    Ok(())
}

/// 损坏的文件不能让其他修改提前生效，删除覆盖项后不应查到旧值。
#[test]
fn failed_reload_is_atomic_and_deletions_retire_overrides() -> Result {
    let data = tempfile::tempdir()?;
    let languages = Languages::install(data.path())?;
    let dir = data.path().join("lang");
    let file = dir.join("it_it.json");
    fs::write(&file, r#"{"command.denied":"No","extra":"old"}"#)?;
    languages.reload()?;
    let old = languages.snapshot();
    fs::write(dir.join("en_us.json"), r#"{"command.denied":"New"}"#)?;
    for invalid in [
        "{",
        r#"{"a":42}"#,
        r#"{"a":"ok","a":"bad"}"#,
        r#"{"a":"ok","A":"bad"}"#,
        r#"{"command.ready":"{typo}"}"#,
        r#"{"command.ready":"missing"}"#,
        r#"{"a":"{unfinished"}"#,
        r#"{"a":"&{undefined}"}"#,
    ] {
        fs::write(&file, invalid)?;
        let error = languages.reload().expect_err("invalid language accepted");
        assert!(error.contains("it_it.json"), "{error}");
        assert!(Arc::ptr_eq(&old, &languages.snapshot()));
        assert_eq!(fs::read_to_string(&file)?, invalid);
    }
    fs::write(&file, r#"{"extra":"current"}"#)?;
    languages.reload()?;
    assert_eq!(
        languages
            .snapshot()
            .text(Some("it_it"), "command.denied", &[]),
        "New"
    );
    assert_eq!(old.text(Some("it_it"), "command.denied", &[]), "No");
    fs::remove_file(file)?;
    languages.reload()?;
    assert_eq!(
        languages.snapshot().text(Some("it_it"), "extra", &[]),
        "extra"
    );
    Ok(())
}

/// 文件别名冲突、无效回退规则和超限文件都要保留上一张表。
#[test]
fn rejects_conflicts_missing_targets_and_oversized_files() -> Result {
    let data = tempfile::tempdir()?;
    let languages = Languages::install(data.path())?;
    let previous = languages.snapshot();
    let dir = data.path().join("lang");
    let alias = dir.join("en-US.json");
    fs::write(&alias, "{}")?;
    assert!(languages.reload().is_err());
    fs::remove_file(alias)?;
    let extra = dir.join("de.json");
    fs::write(&extra, format!("{{}}{}", " ".repeat(256 * 1024)))?;
    assert!(languages.reload().is_err());
    fs::remove_file(extra)?;
    for rules in [
        "default='missing'",
        "default='en_us'\n[families]\nzh='missing'",
        "default='en_us'\n[colors]\nprimary='z'",
    ] {
        fs::write(dir.join("fallbacks.toml"), rules)?;
        assert!(
            languages
                .reload()
                .expect_err("bad rules accepted")
                .contains("fallbacks.toml")
        );
    }
    assert!(Arc::ptr_eq(&previous, &languages.snapshot()));
    Ok(())
}

/// 模板决定组件结构。颜色、标签和其他参数名出现在动态值中时都按原样显示。
#[test]
fn compiles_rich_tags_without_interpreting_inserted_values() -> Result {
    let data = tempfile::tempdir()?;
    let languages = Languages::install(data.path())?;
    let dir = data.path().join("lang");
    fs::write(
        dir.join("en_us.json"),
        r#"{"demo":"[P]&{brand}{user}&#12aB34<lang:key.jump> <keybind:key.jump>&r{amount} {user}"}"#,
    )?;
    fs::write(
        dir.join("fallbacks.toml"),
        "default='en_us'\nprefix='服'\n[colors]\nbrand='B'",
    )?;
    languages.reload()?;
    let catalog = languages.snapshot();
    let template = catalog
        .message(None, "demo")
        .ok_or("missing test message")?;
    let user = "&c{amount}<lang:evil>";
    let args = [("user", user), ("amount", "5")];
    assert_eq!(
        template.render(&args),
        "服&B&c{amount}<lang:evil>&#12aB34<lang:key.jump> <keybind:key.jump>&r5 &c{amount}<lang:evil>"
    );
    let parts: Vec<_> = template
        .parts(&args)
        .filter(|p| !matches!(p, Part::Literal("")))
        .collect();
    assert_eq!(
        parts,
        [
            Part::Literal("服"),
            Part::Color(Some(Color::Palette(11))),
            Part::Argument(user),
            Part::Color(Some(Color::Rgb([18, 171, 52]))),
            Part::Translate("key.jump"),
            Part::Literal(" "),
            Part::Keybind("key.jump"),
            Part::Color(None),
            Part::Argument("5"),
            Part::Literal(" "),
            Part::Argument(user)
        ]
    );
    Ok(())
}

/// 首次补齐模板文件后也必须仍能重载。
#[test]
fn install_accounts_for_files_it_would_write() -> Result {
    let data = tempfile::tempdir()?;
    let dir = data.path().join("lang");
    fs::create_dir(&dir)?;
    let padded = format!("{{}}{}", " ".repeat(256 * 1024 - 2));
    for index in 0..32 {
        fs::write(dir.join(format!("lang_{index}.json")), &padded)?;
    }
    assert!(Languages::install(data.path()).is_err());
    assert!(!dir.join("en_us.json").exists());
    Ok(())
}

/// 重复前缀的原始文件很小，展开后的语言表仍须受限。
#[test]
fn bounds_expanded_templates() -> Result {
    let data = tempfile::tempdir()?;
    let languages = Languages::install(data.path())?;
    let dir = data.path().join("lang");
    fs::write(
        dir.join("fallbacks.toml"),
        format!("default='en_us'\nprefix='{}'", "x".repeat(128)),
    )?;
    let entries: std::collections::HashMap<_, _> = (0..520)
        .map(|i| (format!("key.{i}"), "[P]".repeat(128)))
        .collect();
    let json = serde_json::to_string(&entries)?;
    fs::write(dir.join("a.json"), &json)?;
    fs::write(dir.join("b.json"), json)?;
    let error = languages.reload().expect_err("oversized catalog accepted");
    assert!(error.contains("compiled templates"), "{error}");
    Ok(())
}
