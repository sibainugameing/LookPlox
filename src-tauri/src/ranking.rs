// 検索の正規化・順位付け・利用履歴
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex};
use unicode_normalization::UnicodeNormalization;

/// 全角/半角・大文字小文字・カタカナ/ひらがな・濁点の分解形・アクセントの違いを吸収する
pub(crate) fn fold(text: &str) -> String {
  text
    .nfkd()
    .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
    .nfc()
    .flat_map(char::to_lowercase)
    .map(|c| match c {
      '\u{30A1}'..='\u{30F6}' | '\u{30FD}' | '\u{30FE}' => {
        char::from_u32(c as u32 - 0x60).unwrap_or(c)
      }
      _ => c,
    })
    .collect()
}

/// 検索語を空白で分割する（折りたたみ済みの文字列を渡す）
pub(crate) fn terms(folded: &str) -> Vec<String> {
  folded.split_whitespace().map(str::to_owned).collect()
}

/// 部分一致検索用のn-gram（インデックスは1〜8文字のn-gramを持つ）
pub(crate) fn grams(term: &str, min: usize, max: usize) -> Vec<String> {
  let chars: Vec<char> = term.chars().collect();
  if chars.is_empty() {
    return Vec::new();
  }
  let size = chars.len().min(max).max(min.min(chars.len()));
  let mut out: Vec<String> = chars.windows(size).map(|w| w.iter().collect()).collect();
  out.sort();
  out.dedup();
  out
}

fn is_separator(c: char) -> bool {
  !c.is_alphanumeric()
}

/// 単語の頭文字列（"Visual Studio Code" や "VisualStudio" → "vsc" / "vs"）
fn initials(name: &str) -> String {
  let mut out = String::new();
  let mut previous: Option<char> = None;
  for c in name.chars() {
    let starts_word = match previous {
      None => c.is_alphanumeric(),
      Some(p) => {
        c.is_alphanumeric() && (is_separator(p) || (p.is_lowercase() && c.is_uppercase()))
      }
    };
    if starts_word {
      out.extend(fold(&c.to_string()).chars());
    }
    previous = Some(c);
  }
  out
}

fn is_subsequence(term: &str, name: &str) -> bool {
  let mut chars = name.chars();
  term.chars().all(|t| chars.any(|c| c == t))
}

/// 1つの検索語の一致度。一致しなければNone
fn term_score(term: &str, stem: &str, folded_name: &str, original: &str, fuzzy: bool) -> Option<i64> {
  let term_len = term.chars().count() as i64;
  let name_len = folded_name.chars().count().max(1) as i64;

  if stem == term || folded_name == term {
    return Some(1000);
  }
  if let Some(byte_pos) = folded_name.find(term) {
    let at_start = byte_pos == 0;
    let at_boundary = folded_name[..byte_pos].chars().last().is_none_or(is_separator);
    let base = if at_start { 600 } else if at_boundary { 350 } else { 100 };
    return Some(base + term_len * 100 / name_len);
  }
  if fuzzy {
    if term_len >= 2 && initials(original).starts_with(term) {
      return Some(450);
    }
    if term_len >= 3 && is_subsequence(term, stem) {
      return Some(120);
    }
  }
  None
}

pub(crate) struct Candidate<'a> {
  pub name: &'a str,
  pub path: &'a str,
  pub is_dir: bool,
  pub is_app: bool,
}

const NOISY_DIRS: [&str; 7] = [
  "node_modules", "Library", ".Trash", "site-packages", "__pycache__", "DerivedData", ".git",
];

/// すべての検索語に一致したときだけスコアを返す（高いほど上位）
pub(crate) fn rank(
  terms: &[String],
  candidate: &Candidate,
  stem_of: fn(&str) -> &str,
  usage: u32,
  fuzzy: bool,
) -> Option<i64> {
  if terms.is_empty() {
    return None;
  }
  let folded_name = fold(candidate.name);
  let stem = fold(stem_of(candidate.name));
  let mut score = 0i64;
  for term in terms {
    score += term_score(term, &stem, &folded_name, candidate.name, fuzzy)?;
  }

  if candidate.is_app {
    score += 300;
  } else if candidate.is_dir {
    score += 20;
  }
  score -= folded_name.chars().count() as i64 * 2;

  let wants_hidden = terms.iter().any(|t| t.starts_with('.'));
  let mut depth = 0i64;
  for component in Path::new(candidate.path).components() {
    depth += 1;
    let part = component.as_os_str().to_string_lossy();
    if NOISY_DIRS.contains(&part.as_ref()) {
      score -= 300;
    } else if part.starts_with('.') && part.len() > 1 && !wants_hidden {
      score -= 200;
    }
  }
  score -= depth * 6;
  score += usage.min(30) as i64 * 50;
  Some(score)
}

/// 開いた回数の記録（よく開くものを上位にする）
pub(crate) struct UsageStore {
  counts: Mutex<HashMap<String, u32>>,
  path: Mutex<Option<PathBuf>>,
}

impl UsageStore {
  pub fn new() -> Self {
    Self { counts: Mutex::new(HashMap::new()), path: Mutex::new(None) }
  }

  pub fn attach(&self, path: PathBuf) {
    if let Ok(text) = std::fs::read_to_string(&path) {
      if let Ok(map) = serde_json::from_str::<HashMap<String, u32>>(&text) {
        if let Ok(mut counts) = self.counts.lock() {
          *counts = map;
        }
      }
    }
    if let Ok(mut slot) = self.path.lock() {
      *slot = Some(path);
    }
  }

  pub fn get(&self, path: &str) -> u32 {
    self.counts.lock().ok().and_then(|c| c.get(path).copied()).unwrap_or(0)
  }

  pub fn record(&self, path: &str) {
    let Ok(mut counts) = self.counts.lock() else { return };
    *counts.entry(path.to_owned()).or_insert(0) += 1;
    if counts.len() > 2000 {
      let mut entries: Vec<(String, u32)> = counts.drain().collect();
      entries.sort_by(|a, b| b.1.cmp(&a.1));
      entries.truncate(1500);
      *counts = entries.into_iter().collect();
    }
    let Ok(slot) = self.path.lock() else { return };
    if let (Some(file), Ok(text)) = (slot.as_ref(), serde_json::to_string(&*counts)) {
      let tmp = file.with_extension("tmp");
      if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, file);
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn trim_app(name: &str) -> &str {
    name.strip_suffix(".app").unwrap_or(name)
  }

  fn score(query: &str, name: &str, path: &str, is_app: bool, fuzzy: bool) -> Option<i64> {
    let candidate = Candidate { name, path, is_dir: false, is_app };
    rank(&terms(&fold(query)), &candidate, trim_app, 0, fuzzy)
  }

  #[test]
  fn fold_unifies_width_case_and_kana() {
    assert_eq!(fold("ＳＡＦＡＲＩ"), "safari");
    assert_eq!(fold("ｶﾞｲﾄﾞ"), fold("がいど"));
    assert_eq!(fold("カタカナ"), "かたかな");
    assert_eq!(fold("が"), fold("か\u{3099}"));
    assert_eq!(fold("Résumé"), "resume");
    assert_eq!(fold("＠　ｓａｆ"), "@ saf");
  }

  #[test]
  fn grams_use_windows_up_to_eight() {
    assert_eq!(grams("ab", 1, 8), vec!["ab"]);
    assert_eq!(grams("abcdefghij", 1, 8), vec!["abcdefgh", "bcdefghi", "cdefghij"]);
  }

  #[test]
  fn prefix_beats_inner_match_and_apps_beat_files() {
    let prefix = score("saf", "Safari.app", "/Applications/Safari.app", true, false).unwrap();
    let inner = score("saf", "notes-saf.txt", "/Users/a/notes-saf.txt", false, false).unwrap();
    assert!(prefix > inner);
    assert!(score("saf", "x.txt", "/a/x.txt", false, false).is_none());
  }

  #[test]
  fn all_terms_must_match() {
    assert!(score("report 2024", "report_2024.pdf", "/a/report_2024.pdf", false, false).is_some());
    assert!(score("report 2023", "report_2024.pdf", "/a/report_2024.pdf", false, false).is_none());
  }

  #[test]
  fn initials_and_subsequence_work_for_apps_only() {
    assert!(score("vsc", "Visual Studio Code.app", "/Applications/Visual Studio Code.app", true, true).is_some());
    assert!(score("chrm", "Google Chrome.app", "/Applications/Google Chrome.app", true, true).is_some());
    assert!(score("vsc", "Visual Studio Code.app", "/Applications/Visual Studio Code.app", true, false).is_none());
  }

  #[test]
  fn hidden_and_noisy_paths_rank_lower() {
    let normal = score("config", "config.json", "/Users/a/config.json", false, false).unwrap();
    let noisy = score("config", "config.json", "/Users/a/node_modules/x/config.json", false, false).unwrap();
    assert!(normal > noisy);
  }
}
