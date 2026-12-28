//! 每个插件独立维护一份语言表。读者共用不可变快照，重载成功才切换版本。
mod files;
mod load;
mod template;

use files::{ENGLISH, normalize};
use std::{
    borrow::Cow,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, RwLock},
};
pub use template::{Color, Part, Template};

/// 单个插件的数据目录和当前语言表，可在多个线程之间共享。
pub struct Languages {
    dir: PathBuf,
    active: RwLock<Arc<Catalog>>,
    reloading: Mutex<()>,
}

impl Languages {
    /// 从插件数据目录下的 lang/ 加载译文，首次安装时只补缺失的文件。
    pub fn install(data_dir: &Path) -> Result<Self, String> {
        Self::open(data_dir.join("lang"), true)
    }

    /// 从已有的 lang/ 目录加载，适用于只授予读取权限的插件。
    pub fn read_only(data_dir: &Path) -> Result<Self, String> {
        Self::open(data_dir.join("lang"), false)
    }

    /// 构建第一份快照，文件无效时将路径和原因返回给插件。
    fn open(dir: PathBuf, seed: bool) -> Result<Self, String> {
        let catalog = load::read(&dir, seed)?;
        Ok(Self {
            dir,
            active: RwLock::new(Arc::new(catalog)),
            reloading: Mutex::new(()),
        })
    }

    /// 同一批消息可以共用快照。新一批消息重新获取即可看到最近成功的重载。
    pub fn snapshot(&self) -> Arc<Catalog> {
        Arc::clone(
            &self
                .active
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    /// 完整重读文件并返回可用语种数。并发重载直接报错，读取和校验期间不阻塞查询。
    pub fn reload(&self) -> Result<usize, String> {
        let _writer = self
            .reloading
            .try_lock()
            .map_err(|_| "language reload in progress")?;
        let next = Arc::new(load::read(&self.dir, false)?);
        let count = next.packs.len();
        let mut active = self
            .active
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = std::mem::replace(&mut *active, next);
        drop(active);
        drop(previous);
        Ok(count)
    }
}

type Pack = HashMap<String, Template>;

/// 已合并同语种内置和外部译文的快照，不保存任何玩家或宿主资源。
pub struct Catalog {
    packs: HashMap<String, Pack>,
    rules: load::Rules,
}

impl Catalog {
    /// 按消息查找地区、通用语言、指定语言族、服务器默认语言和英语。
    /// 传入 None 表示控制台。消息键忽略 ASCII 大小写。
    pub fn message(&self, client: Option<&str>, key: &str) -> Option<&Template> {
        // Minecraft 和代码里的键通常已经规范化，命中时省去两次字符串扫描。
        let client = client.filter(|_| self.rules.client_language);
        let first = client.unwrap_or(&self.rules.default);
        if let Some(message) = self.packs.get(first).and_then(|pack| pack.get(key)) {
            return Some(message);
        }
        let locale = normalize(first);
        let lower = key
            .bytes()
            .any(|c| c.is_ascii_uppercase())
            .then(|| key.to_ascii_lowercase());
        let key = lower.as_deref().unwrap_or(key);
        let lookup = |name: &str| self.packs.get(name)?.get(key);
        if (lower.is_some() || locale != first)
            && let Some(message) = lookup(&locale)
        {
            return Some(message);
        }
        if client.is_some() {
            let family = locale
                .split_once('_')
                .map_or(locale.as_ref(), |(lang, _)| lang);
            if family != locale
                && let Some(message) = lookup(family)
            {
                return Some(message);
            }
            if let Some(message) = self
                .rules
                .families
                .get(family)
                .and_then(|name| lookup(name))
            {
                return Some(message);
            }
            if self.rules.default != ENGLISH
                && let Some(message) = lookup(&self.rules.default)
            {
                return Some(message);
            }
        }
        lookup(ENGLISH)
    }

    /// 返回普通字符串。缺少译文时借用原键名，富文本请使用适配器的 component。
    pub fn text<'a>(
        &'a self,
        client: Option<&str>,
        key: &'a str,
        args: &[(&str, &str)],
    ) -> Cow<'a, str> {
        self.message(client, key)
            .map_or(Cow::Borrowed(key), |t| t.render(args))
    }
}
