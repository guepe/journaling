//! Étiquettes `#mot`, reconnues comme Obsidian (port de `tagsInText`, `toggleTag`).
use crate::reading::Block;
use regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[\s(\[,;])#([\p{L}\p{N}_/-]+)").unwrap());
static TAG_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*#[\p{L}\p{N}_/-]+)+\s*$").unwrap());

pub fn tag_key(tag: &str) -> String {
    tag.trim_start_matches('#').nfc().collect::<String>().to_lowercase()
}

pub fn clean_tag(raw: &str) -> Option<String> {
    let t: String = raw.trim().trim_start_matches('#').trim_end_matches(['/', '-']).nfc().collect();
    let ok = !t.is_empty()
        && t.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '/' | '-'))
        && t.chars().any(char::is_alphabetic)
        && t.chars().count() <= 60;
    ok.then_some(t)
}

pub fn tags_in_text(text: &str) -> Vec<String> {
    let mut found: Vec<(String, String)> = Vec::new();
    for m in TAG_RE.captures_iter(text) {
        if let Some(tag) = clean_tag(&m[2]) {
            let key = tag_key(&tag);
            if !found.iter().any(|(k, _)| *k == key) {
                found.push((key, tag));
            }
        }
    }
    found.into_iter().map(|(_, t)| t).collect()
}

pub fn tags_of(blocks: &[Block]) -> Vec<String> {
    let text: Vec<&str> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Paragraph(t) | Block::Heading { text: t, .. } => Some(t.as_str()),
            _ => None,
        })
        .collect();
    tags_in_text(&text.join("\n"))
}

pub fn has_tag(text: &str, tag: &str) -> bool {
    let key = tag_key(tag);
    tags_in_text(text).iter().any(|t| tag_key(t) == key)
}

/// Ajoute l'étiquette sur une dernière ligne d'étiquettes, ou la retire partout.
pub fn toggle_tag(text: &str, tag: &str) -> Result<String, &'static str> {
    let clean = clean_tag(tag).ok_or("Étiquette invalide : des lettres ou chiffres, sans espace.")?;
    if has_tag(text, &clean) {
        let key = tag_key(&clean);
        let lines: Vec<String> = text
            .split('\n')
            .map(|line| {
                let next = TAG_RE.replace_all(line, |c: &regex::Captures| {
                    if clean_tag(&c[2]).is_some_and(|f| tag_key(&f) == key) { c[1].to_string() } else { c[0].to_string() }
                });
                if next == line {
                    line.to_string()
                } else {
                    let mut s = next.to_string();
                    while s.contains("  ") {
                        s = s.replace("  ", " ");
                    }
                    s.trim().to_string()
                }
            })
            .collect();
        return Ok(lines.join("\n").trim_end().to_string());
    }
    let body = text.trim_end();
    let last = body.rsplit('\n').next().unwrap_or("");
    Ok(if !body.is_empty() && TAG_LINE.is_match(last) {
        format!("{body} #{clean}")
    } else if body.is_empty() {
        format!("#{clean}")
    } else {
        format!("{body}\n\n#{clean}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::reading_of;

    #[test]
    fn reconnues_comme_obsidian() {
        assert_eq!(
            tags_in_text("Une #famille, (#voyage) https://x.com/#ancre #2026 #été-2026/ #Famille a#b"),
            ["famille", "voyage", "été-2026"]
        );
        let blocks = reading_of("---\ntags: [daily]\n---\nPique-nique #famille\n\n<!-- #cache -->\n```\n#code\n```\n").blocks;
        assert_eq!(tags_of(&blocks), ["famille"]);
    }

    #[test]
    fn aller_retour() {
        let mut t = "Un beau jour.".to_string();
        t = toggle_tag(&t, "famille").unwrap();
        assert_eq!(t, "Un beau jour.\n\n#famille");
        t = toggle_tag(&t, "#voyage").unwrap();
        assert_eq!(t, "Un beau jour.\n\n#famille #voyage");
        t = toggle_tag(&t, "FAMILLE").unwrap();
        assert_eq!(t, "Un beau jour.\n\n#voyage");
        t = toggle_tag(&t, "voyage").unwrap();
        assert_eq!(t, "Un beau jour.");
        assert_eq!(toggle_tag("", "famille").unwrap(), "#famille");
        assert_eq!(toggle_tag("  code indenté\nAvec #famille ici.", "famille").unwrap(), "  code indenté\nAvec ici.");
        for bad in ["deux mots", "2026", "", "#"] {
            assert!(toggle_tag("x", bad).is_err(), "{bad}");
        }
    }
}
