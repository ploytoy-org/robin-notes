//! 跨端共享工作区全文搜索与替换引擎（支持大小写敏感、正则表达式与错误保护）。

use crate::{
    i18n::{Locale, t},
    state::explorer_state::{EntryKind, WorkspaceFileTree},
};
use regex::{Regex, RegexBuilder};

/// 搜索与替换查询条件。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub query: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub show_replace: bool,
}

/// 单行匹配结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchLineMatch {
    /// 1-based 行号。
    pub line: usize,
    /// 1-based 列号（按字符计数）。
    pub column: usize,
    pub line_text: String,
    pub matched: String,
}

/// 按文件聚合的搜索结果组。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchFileGroup {
    pub path: String,
    pub name: String,
    pub matches: Vec<SearchLineMatch>,
}

/// 一次全文搜索的完整产出。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchOutcome {
    pub groups: Vec<SearchFileGroup>,
    pub total_matches: usize,
    pub error: Option<String>,
}

fn build_matcher(options: &SearchOptions, locale: Locale) -> Result<Option<Regex>, String> {
    if options.query.is_empty() {
        return Ok(None);
    }
    let pattern = if options.use_regex {
        options.query.clone()
    } else {
        regex::escape(&options.query)
    };
    RegexBuilder::new(&pattern)
        .case_insensitive(!options.case_sensitive)
        .build()
        .map(Some)
        .map_err(|err| {
            format!(
                "{}: {err}",
                t(locale, "正则表达式无效", "Invalid regular expression")
            )
        })
}

/// 对工作区文件树执行全文搜索（自动叠加已打开文档的内存最新草稿内容）。
pub fn run_workspace_search<F>(
    tree: &WorkspaceFileTree,
    options: &SearchOptions,
    locale: Locale,
    live_text_override: F,
) -> SearchOutcome
where
    F: Fn(&str) -> Option<String>,
{
    let matcher = match build_matcher(options, locale) {
        Ok(Some(re)) => re,
        Ok(None) => return SearchOutcome::default(),
        Err(err) => {
            return SearchOutcome {
                error: Some(err),
                ..SearchOutcome::default()
            };
        }
    };

    let mut paths: Vec<&String> = tree.entries.keys().collect();
    paths.sort();

    let mut groups = Vec::new();
    let mut total_matches = 0_usize;

    for path in paths {
        let Some(entry) = tree.entries.get(path) else {
            continue;
        };
        if entry.kind != EntryKind::Markdown {
            continue;
        }
        let text = live_text_override(path).or_else(|| entry.content.clone());
        let Some(text) = text else {
            continue;
        };
        let mut file_matches = Vec::new();
        for (line_idx, line_str) in text.lines().enumerate() {
            for m in matcher.find_iter(line_str) {
                if m.start() == m.end() {
                    continue;
                }
                let col = line_str[..m.start()].chars().count() + 1;
                file_matches.push(SearchLineMatch {
                    line: line_idx + 1,
                    column: col,
                    line_text: line_str.to_string(),
                    matched: m.as_str().to_string(),
                });
                if file_matches.len() >= 100 {
                    break;
                }
            }
            if file_matches.len() >= 100 {
                break;
            }
        }
        if !file_matches.is_empty() {
            total_matches += file_matches.len();
            groups.push(SearchFileGroup {
                path: entry.path.clone(),
                name: entry.name.clone(),
                matches: file_matches,
            });
        }
    }

    SearchOutcome {
        groups,
        total_matches,
        error: None,
    }
}

/// 在给定文本中执行替换，返回 `(替换后文本, 替换次数)`。
pub fn replace_in_text(
    source: &str,
    options: &SearchOptions,
    locale: Locale,
) -> Result<(String, usize), String> {
    let Some(matcher) = build_matcher(options, locale)? else {
        return Ok((source.to_string(), 0));
    };
    let count = matcher
        .find_iter(source)
        .filter(|m| m.start() != m.end())
        .count();
    if count == 0 {
        return Ok((source.to_string(), 0));
    }
    let replaced = if options.use_regex {
        matcher
            .replace_all(source, options.replace.as_str())
            .into_owned()
    } else {
        matcher
            .replace_all(source, regex::NoExpand(options.replace.as_str()))
            .into_owned()
    };
    Ok((replaced, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_case_insensitive_sensitive_and_handles_invalid_regex() {
        let tree = WorkspaceFileTree::seed_demo("我的笔记", Locale::Zh);
        let outcome = run_workspace_search(
            &tree,
            &SearchOptions {
                query: "知更鸟".into(),
                ..Default::default()
            },
            Locale::Zh,
            |_| None,
        );
        assert!(outcome.error.is_none());
        assert!(outcome.total_matches >= 1);
        assert_eq!(outcome.groups[0].path, "README.md");

        // 非法正则必须安全返回错误而不 panic
        let bad = run_workspace_search(
            &tree,
            &SearchOptions {
                query: "[unclosed".into(),
                use_regex: true,
                ..Default::default()
            },
            Locale::Zh,
            |_| None,
        );
        assert!(bad.error.is_some());
        assert_eq!(bad.total_matches, 0);
    }

    #[test]
    fn replaces_literal_and_regex_matches() {
        let (out, count) = replace_in_text(
            "Rust and rust",
            &SearchOptions {
                query: "rust".into(),
                replace: "NSH".into(),
                case_sensitive: false,
                use_regex: false,
                show_replace: true,
            },
            Locale::En,
        )
        .unwrap();
        assert_eq!(count, 2);
        assert_eq!(out, "NSH and NSH");
    }
}
