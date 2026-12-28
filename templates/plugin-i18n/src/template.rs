//! 文件加载时定位参数与客户端标签，发送时只读原文切片。
use std::{borrow::Cow, collections::HashMap};

const MAX_TEXT: usize = 16 * 1024;
const MAX_ARGUMENTS: usize = 32;
const MAX_TOKENS: usize = 128;

/// Minecraft 调色板索引或三个 RGB 分量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Palette(u8),
    Rgb([u8; 3]),
}

impl Color {
    /// 主题和内联颜色码共用相同的十六进制规则。
    pub(crate) fn parse(value: &str) -> Option<Self> {
        if let Some(hex) = value.strip_prefix('#') {
            if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
            return Some(Self::Rgb([r, g, b]));
        }
        if value.len() != 1 {
            return None;
        }
        Some(Self::Palette(value.chars().next()?.to_digit(16)? as u8))
    }
}

/// 仅模板能生成格式和客户端组件，参数值始终是普通文本。
#[derive(Debug, PartialEq, Eq)]
pub enum Part<'a> {
    Literal(&'a str),
    Argument(&'a str),
    Color(Option<Color>),
    Translate(&'a str),
    Keybind(&'a str),
}

#[derive(Clone, Copy)]
enum Kind {
    Argument,
    Color(Option<Color>),
    Translate,
    Keybind,
}

struct Token {
    start: usize,
    end: usize,
    kind: Kind,
}

/// 一条已编译的消息。位置全部指向同一份 UTF-8 原文。
pub struct Template {
    source: Box<str>,
    tokens: Box<[Token]>,
    rich: bool,
}

/// 只解析完整标签，保留未知标签与未闭合的尖括号。
fn tag(tail: &str) -> Option<(Kind, usize)> {
    let end = tail.find(['<', '>'])?;
    if tail.as_bytes()[end] != b'>' {
        return None;
    }
    let (kind, key) = tail[..end].split_once(':')?;
    if key.is_empty() || key.contains(['{', '}']) || key.contains(char::is_whitespace) {
        return None;
    }
    let kind = match kind {
        "lang" => Kind::Translate,
        "keybind" => Kind::Keybind,
        _ => return None,
    };
    Some((kind, end + 1))
}

/// 解析调色板、RGB 和重置码，残缺标记保留原文。
fn color(tail: &str) -> Option<(Kind, usize)> {
    let length = if tail.starts_with("&#") { 8 } else { 2 };
    let code = tail.get(1..length)?;
    let value = if code.eq_ignore_ascii_case("r") {
        None
    } else {
        Some(Color::parse(code)?)
    };
    Some((Kind::Color(value), length))
}

impl Template {
    /// 展开服主设置的前缀和颜色，限制单条消息的工作量。
    pub(crate) fn compile(
        mut source: String,
        prefix: &str,
        colors: &HashMap<String, String>,
    ) -> Result<Self, String> {
        if source.len() > MAX_TEXT {
            return Err("message exceeds 16 KiB".into());
        }
        if source.contains("[P]") {
            source = source.replace("[P]", prefix);
        }
        if source.contains("&{") {
            let mut result = String::with_capacity(source.len());
            let mut rest = source.as_str();
            while let Some((before, tail)) = rest.split_once("&{") {
                let (name, after) = tail.split_once('}').ok_or("unclosed color name")?;
                let code = colors
                    .get(name)
                    .ok_or_else(|| format!("unknown color {name:?}"))?;
                result.push_str(before);
                result.push('&');
                result.push_str(code);
                rest = after;
            }
            result.push_str(rest);
            source = result;
        }
        if source.len() > MAX_TEXT {
            return Err("expanded message exceeds 16 KiB".into());
        }
        let mut tokens = Vec::new();
        let mut arguments = 0;
        let mut end = 0;
        for (start, marker) in source.match_indices(['{', '}', '&', '<']) {
            if start < end {
                continue;
            }
            let tail = &source[start..];
            let (kind, length) = match marker {
                "{" => {
                    let (name, _) = tail[1..].split_once('}').ok_or("unclosed placeholder")?;
                    if name.is_empty()
                        || !name
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
                    {
                        return Err(format!("invalid placeholder {name:?}"));
                    }
                    arguments += 1;
                    (Kind::Argument, name.len() + 2)
                }
                "}" => return Err("unexpected closing brace".into()),
                "&" => match color(tail) {
                    Some(code) => code,
                    None => continue,
                },
                _ => match tag(&tail[1..]) {
                    Some((kind, len)) => (kind, len + 1),
                    None => continue,
                },
            };
            if arguments > MAX_ARGUMENTS || tokens.len() >= MAX_TOKENS {
                return Err("too many placeholders or formatting codes".into());
            }
            end = start + length;
            tokens.push(Token { start, end, kind });
        }
        Ok(Self {
            source: source.into_boxed_str(),
            rich: tokens.len() != arguments,
            tokens: tokens.into_boxed_slice(),
        })
    }

    /// 前缀展开后的正文和预编译标记共同占用快照预算。
    pub(crate) fn bytes(&self) -> usize {
        self.source.len() + std::mem::size_of_val(&*self.tokens)
    }

    /// 用于校验各语言声明的参数，可调整顺序并重复使用。
    pub(crate) fn names(&self) -> Vec<&str> {
        let mut names: Vec<_> = self
            .tokens
            .iter()
            .filter(|t| matches!(t.kind, Kind::Argument))
            .map(|t| &self.source[t.start + 1..t.end - 1])
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// 不含颜色或客户端标签时可直接创建一个文本组件。
    pub fn is_rich(&self) -> bool {
        self.rich
    }

    /// 返回带原始格式标记的字符串。没有参数时直接借用，缺参保留原占位符。
    pub fn render<'a>(&'a self, args: &[(&str, &str)]) -> Cow<'a, str> {
        if self.tokens.is_empty() || args.is_empty() {
            return Cow::Borrowed(&self.source);
        }
        let mut result = String::with_capacity(self.source.len());
        let mut start = 0;
        for token in &self.tokens {
            if matches!(token.kind, Kind::Argument) {
                let raw = &self.source[token.start..token.end];
                if let Some(value) = argument(raw, args) {
                    result.push_str(&self.source[start..token.start]);
                    result.push_str(value);
                    start = token.end;
                }
            }
        }
        result.push_str(&self.source[start..]);
        Cow::Owned(result)
    }

    /// 为 SDK 适配器生成组件片段。已插入的参数不会再参与格式解析。
    pub fn parts<'a>(&'a self, args: &'a [(&str, &str)]) -> impl Iterator<Item = Part<'a>> {
        let mut start = 0;
        let body = self.tokens.iter().flat_map(move |token| {
            let before = &self.source[start..token.start];
            start = token.end;
            let raw = &self.source[token.start..token.end];
            let part = match token.kind {
                Kind::Argument => argument(raw, args).map_or(Part::Literal(raw), Part::Argument),
                Kind::Color(value) => Part::Color(value),
                Kind::Translate => Part::Translate(&raw["<lang:".len()..raw.len() - 1]),
                Kind::Keybind => Part::Keybind(&raw["<keybind:".len()..raw.len() - 1]),
            };
            [Part::Literal(before), part]
        });
        let tail = self.tokens.last().map_or(0, |t| t.end);
        body.chain([Part::Literal(&self.source[tail..])])
    }
}

/// 同一个参数名多次传入时使用第一个值。
fn argument<'a>(raw: &str, args: &[(&str, &'a str)]) -> Option<&'a str> {
    let name = &raw[1..raw.len() - 1];
    args.iter()
        .find(|(k, _)| *k == name)
        .map(|(_, value)| *value)
}
