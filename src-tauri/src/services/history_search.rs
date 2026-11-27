use pinyin::ToPinyin;

pub fn fuzzy_score(value: &str, term: &str, allow_pinyin: bool) -> i32 {
    let value = value.trim();
    if value.is_empty() {
        return 0;
    }
    let value = value.to_lowercase();
    if value == term {
        return 4;
    }
    if value.contains(term) {
        return 3;
    }
    if term.chars().count() < 2 {
        return 0;
    }

    if allow_pinyin && term.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        let mut initials = String::new();
        let mut full = String::new();
        let mut has_pinyin = false;
        for ch in value.chars() {
            if let Some(pinyin) = ch.to_pinyin() {
                has_pinyin = true;
                initials.push_str(pinyin.first_letter());
                full.push_str(pinyin.plain());
            } else if ch.is_ascii_alphanumeric() {
                initials.push(ch);
                full.push(ch);
            } else {
                initials.push(' ');
                full.push(' ');
            }
        }
        if has_pinyin && (initials.contains(term) || full.contains(term)) {
            return 2;
        }
    }

    // Match omissions within a short span so distant letters in long prose
    // do not turn an unrelated item into a result.
    let mut wanted = term.chars();
    let Some(first) = wanted.next() else { return 0 };
    let budget = term.chars().count().saturating_mul(2).saturating_add(2);
    for (offset, ch) in value.char_indices() {
        if ch != first {
            continue;
        }
        let mut next = term.chars().skip(1);
        let mut target = next.next();
        for candidate in value[offset + ch.len_utf8()..].chars().take(budget) {
            if target == Some(candidate) {
                target = next.next();
                if target.is_none() {
                    return 1;
                }
            }
        }
    }
    0
}

pub fn metadata_score(
    entry: &crate::domain::models::ClipboardEntry,
    term: &str,
    tag_only: bool,
    note_only: bool,
) -> i32 {
    if tag_only {
        return if entry.tags.iter().any(|tag| tag.to_lowercase() == term) { 4 } else { 0 };
    }
    let note = fuzzy_score(&entry.note, term, true);
    if note_only {
        return note;
    }
    note.max(entry.tags.iter().map(|tag| fuzzy_score(tag, term, true)).max().unwrap_or(0))
}

pub fn body_score(entry: &crate::domain::models::ClipboardEntry, term: &str) -> i32 {
    let source = fuzzy_score(&entry.source_app, term, false);
    if matches!(entry.content_type.as_str(), "text" | "url" | "code" | "rich_text") {
        source.max(fuzzy_score(&entry.preview, term, false))
            .max(fuzzy_score(&entry.content, term, false))
    } else {
        source
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_chinese_initials_and_full_pinyin() {
        assert_eq!(fuzzy_score("模板", "mb", true), 2);
        assert_eq!(fuzzy_score("回帖模板", "mb", true), 2);
        assert_eq!(fuzzy_score("拼音", "pinyin", true), 2);
        assert_eq!(fuzzy_score("模板", "模板", true), 4);
        assert_eq!(fuzzy_score("回帖模板", "zzz", true), 0);
    }
}
