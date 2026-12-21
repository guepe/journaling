//! Lecture d'une note : un seul modèle pour les aperçus, la recherche et la journée.
//! Port de `readingBlocks`, `readingOf` et `plainBody` de l'extension.
//! Le texte n'est jamais interprété comme HTML : les balises sont retirées.

use crate::place::{Place, place_of_line};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(String),
    Heading { level: usize, text: String },
    Time(String),
    Image { target: String, caption: String },
    Place { label: String, place: Place },
}

impl Block {
    /// Texte brut du bloc (les images et lieux n'en ont pas).
    pub fn text(&self) -> Option<&str> {
        match self {
            Block::Paragraph(t) | Block::Time(t) | Block::Heading { text: t, .. } => Some(t),
            _ => None,
        }
    }
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}
re!(FRONTMATTER, r"(?s)^---[ \t]*\r?\n.*?\r?\n---[ \t]*(?:\r?\n|$)");
re!(HTML_COMMENT, r"(?s)<!--.*?-->");
re!(TEMPLATER, r"(?s)<%.*?%>");
re!(TAG_HTML, r"<[^>]*>");
re!(WIKILINK, r"\[\[([^\]|]+)(?:\|([^\]]+))?\]\]");
re!(MD_LINK, r"\[([^\]]+)\]\([^)]+\)");
re!(TASK_ITEM, r"(?m)^\s*[-*]\s+\[[ xX]\]\s*");
re!(LIST_ITEM, r"(?m)^\s*[-*]\s+");
re!(EMBED, r"!\[\[([^\]]+)\]\]|!\[([^\]]*)\]\((<[^>]+>|[^)]+)\)");
re!(FENCE, r"^\s{0,3}(`{3,}|~{3,})(.*)$");
re!(NAV_LINE, r"^\s*<<");
re!(HEADING, r"^\s{0,3}(#{1,6})\s+(.+?)\s*#*\s*$");
re!(HOUR, r"^(?:[01]\d|2[0-3]):[0-5]\d$");
re!(SCHEME, r"(?i)^[a-z][a-z0-9+.-]*:");
re!(IMAGE_EXT, r"(?i)\.(jpe?g|png|gif|webp|heic|heif)$");
re!(TITLE_QUOTE, r#"\s+["'].*$"#);
re!(SENTENCE, r"(?s)^(.*?[.!?…])(?:\s+|$)(.*)$");

/// Corps de la note, sans BOM ni frontmatter.
pub fn body_of(raw: &str) -> &str {
    let s = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    FRONTMATTER.find(s).map_or(s, |m| &s[m.end()..])
}

pub fn inline_text(text: &str) -> String {
    let t = TAG_HTML.replace_all(text, "");
    let t = WIKILINK.replace_all(&t, |c: &regex::Captures| {
        c.get(2).map_or(c[1].to_string(), |a| a.as_str().to_string())
    });
    let t = MD_LINK.replace_all(&t, |c: &regex::Captures| c[1].to_string());
    let t = TASK_ITEM.replace_all(&t, "• ");
    let t = LIST_ITEM.replace_all(&t, "• ");
    let t = t.replace("**", "").replace("__", "").replace("~~", "").replace('`', "");
    t.trim().to_string()
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

struct Embed {
    start: usize,
    end: usize,
    target: Option<String>,
    caption: String,
}

fn image_embeds(text: &str) -> Vec<Embed> {
    EMBED
        .captures_iter(text)
        .map(|c| {
            let whole = c.get(0).unwrap();
            let raw = match c.get(1) {
                Some(w) => w.as_str().split('|').next().unwrap_or("").to_string(),
                None => {
                    let t = c[3].trim_start_matches('<').trim_end_matches('>');
                    TITLE_QUOTE.replace(t, "").to_string()
                }
            };
            let target = percent_decode(&raw)
                .map(|d| d.split('#').next().unwrap_or("").trim().to_string())
                .filter(|t| !t.is_empty() && !SCHEME.is_match(t) && !t.starts_with("//") && IMAGE_EXT.is_match(t));
            let caption = if c.get(1).is_some() { String::new() } else { inline_text(&c[2]) };
            Embed { start: whole.start(), end: whole.end(), target, caption }
        })
        .collect()
}

pub fn is_rubric(text: &str) -> bool {
    matches!(text.to_lowercase().as_str(), "un petit bonheur" | "en vrac")
}

fn is_rule(line: &str) -> bool {
    let mut chars = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = chars.next() else { return false };
    "-*_".contains(first) && chars.clone().count() >= 2 && chars.all(|c| c == first)
}

fn flush(paragraph: &mut Vec<String>, blocks: &mut Vec<Block>) {
    let text = inline_text(&paragraph.join("\n"));
    if !text.is_empty() {
        blocks.push(Block::Paragraph(text));
    }
    paragraph.clear();
}

pub fn reading_blocks(raw: &str) -> Vec<Block> {
    let source = HTML_COMMENT.replace_all(body_of(raw), "");
    let source = TEMPLATER.replace_all(&source, "");
    let mut blocks = Vec::new();
    let mut paragraph: Vec<String> = Vec::new();
    let mut fence: Option<String> = None;
    for line in source.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(c) = FENCE.captures(line) {
            match &fence {
                None => {
                    flush(&mut paragraph, &mut blocks);
                    fence = Some(c[1].to_string());
                }
                Some(f) if c[1].starts_with(&f[..1]) && c[1].len() >= f.len() && c[2].trim().is_empty() => fence = None,
                _ => {}
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        if line.trim().is_empty() || NAV_LINE.is_match(line) || is_rule(line) {
            flush(&mut paragraph, &mut blocks);
            continue;
        }
        if let Some(h) = HEADING.captures(line) {
            flush(&mut paragraph, &mut blocks);
            let text = inline_text(&h[2]);
            if !text.is_empty() {
                blocks.push(if HOUR.is_match(&text) { Block::Time(text) } else { Block::Heading { level: h[1].len(), text } });
            }
            continue;
        }
        if let Some((label, place)) = place_of_line(line) {
            flush(&mut paragraph, &mut blocks);
            blocks.push(Block::Place { label, place });
            continue;
        }
        let embeds = image_embeds(line);
        if embeds.is_empty() {
            paragraph.push(line.to_string());
            continue;
        }
        let mut cursor = 0;
        for e in embeds {
            paragraph.push(line[cursor..e.start].to_string());
            flush(&mut paragraph, &mut blocks);
            if let Some(target) = e.target {
                blocks.push(Block::Image { target, caption: e.caption });
            }
            cursor = e.end;
        }
        paragraph.push(line[cursor..].to_string());
    }
    flush(&mut paragraph, &mut blocks);
    let keep: Vec<bool> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let sparse = matches!(b, Block::Time(_)) || matches!(b, Block::Heading { text, .. } if is_rubric(text));
            !sparse || matches!(blocks.get(i + 1), Some(Block::Paragraph(_) | Block::Image { .. } | Block::Place { .. }))
        })
        .collect();
    blocks.into_iter().zip(keep).filter_map(|(b, k)| k.then_some(b)).collect()
}

fn short_text(text: &str, limit: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= limit {
        return text.to_string();
    }
    let cut: String = chars[..limit - 1].iter().collect();
    format!("{}…", cut.trim_end())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub title: String,
    pub excerpt: String,
    pub reader_title: Option<String>,
    pub blocks: Vec<Block>,
    pub empty: bool,
}

pub fn reading_of(raw: &str) -> Reading {
    let original = reading_blocks(raw);
    let mut blocks = original.clone();
    let reader_title = match blocks.first() {
        Some(Block::Heading { text, .. }) if !is_rubric(text) => {
            let t = text.clone();
            blocks.remove(0);
            Some(t)
        }
        _ => None,
    };
    let mut paragraphs: Vec<String> = blocks
        .iter()
        .filter_map(|b| if let Block::Paragraph(t) = b { Some(t.split_whitespace().collect::<Vec<_>>().join(" ")) } else { None })
        .collect();
    let mut title = reader_title.clone().unwrap_or_default();
    let mut remainder = String::new();
    if title.is_empty() && !paragraphs.is_empty() {
        let lead = paragraphs.remove(0);
        match SENTENCE.captures(&lead).filter(|c| c[1].chars().count() <= 90) {
            Some(c) => {
                title = c[1].to_string();
                remainder = c[2].to_string();
            }
            None if lead.chars().count() <= 90 => title = lead,
            None => {
                let chars: Vec<char> = lead.chars().collect();
                let prefix: Vec<char> = chars[..89].to_vec();
                let boundary = prefix.iter().rposition(|&c| c == ' ').filter(|&b| b > 40);
                let cut = boundary.unwrap_or(prefix.len());
                let head: String = prefix[..cut].iter().collect();
                title = format!("{}…", head.trim_end());
                remainder = chars[cut..].iter().collect::<String>().trim_start().to_string();
            }
        }
    }
    let has_images = original.iter().any(|b| matches!(b, Block::Image { .. }));
    let fallback = if has_images { "Un moment en photo" } else { "Une journée à compléter" };
    let excerpt = std::iter::once(remainder).chain(paragraphs).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    Reading {
        title: short_text(if title.is_empty() { fallback } else { &title }, 90),
        excerpt: short_text(&excerpt, 240),
        reader_title,
        blocks,
        empty: original.is_empty(),
    }
}

/// Texte de recherche : tout le texte lisible de la note.
pub fn plain_body(raw: &str) -> String {
    reading_blocks(raw).iter().filter_map(Block::text).collect::<Vec<_>>().join("\n\n")
}

/// Cibles d'images locales, sans doublon, dans l'ordre.
pub fn local_images(raw: &str) -> Vec<String> {
    let mut seen = Vec::new();
    for b in reading_blocks(raw) {
        if let Block::Image { target, .. } = b {
            if !seen.contains(&target) {
                seen.push(target);
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(blocks: &[Block]) -> Vec<&'static str> {
        blocks
            .iter()
            .map(|b| match b {
                Block::Paragraph(_) => "paragraph",
                Block::Heading { .. } => "heading",
                Block::Time(_) => "time",
                Block::Image { .. } => "image",
                Block::Place { .. } => "place",
            })
            .collect()
    }

    #[test]
    fn apercu_sans_pollution() {
        let raw = "---\nsecret: caché\n---\n<< [[Hier]] | [[Demain]] >>\n### Un Petit bonheur\n\nUn **beau** jour.\n![[photo.png]]\n<!-- reçu -->\n";
        let r = reading_of(raw);
        assert_eq!((r.title.as_str(), r.excerpt.as_str()), ("Un beau jour.", ""));
        assert!(!plain_body(raw).contains("secret"));
    }

    #[test]
    fn images_locales_seulement() {
        let raw = "![[Photos/été.jpg|200]] ![x](<Photos/a b.png>) ![[Photos/été.jpg]] \
            ![x](https://exemple.fr/a.png) ![[https://exemple.fr/b.png]] ![x](//exemple.fr/c.png) \
            ![x](data:image/png;base64,abc) ![[script.svg]]\n```\n![[code.png]]\n```";
        assert_eq!(local_images(raw), vec!["Photos/été.jpg", "Photos/a b.png"]);
    }

    #[test]
    fn paragraphe_court_pas_repete() {
        let r = reading_of("Un souvenir tout simple.");
        assert_eq!((r.title.as_str(), r.excerpt.as_str()), ("Un souvenir tout simple.", ""));
        assert_eq!(r.reader_title, None);
        assert_eq!(r.blocks, vec![Block::Paragraph("Un souvenir tout simple.".into())]);
    }

    #[test]
    fn suite_du_paragraphe() {
        let r = reading_of("Un moment dehors. Le vent était tombé.\n\nUne longue conversation.");
        assert_eq!(r.title, "Un moment dehors.");
        assert_eq!(r.excerpt, "Le vent était tombé. Une longue conversation.");
        let r = reading_of("Un titre.\n\nLa suite du souvenir.");
        assert_eq!((r.title.as_str(), r.excerpt.as_str()), ("Un titre.", "La suite du souvenir."));
    }

    #[test]
    fn titre_explicite() {
        let r = reading_of("# Promenade au bord de l’eau\n\nLe récit commence ici.\n\n## Le retour\n\nQuelques mots.");
        assert_eq!(r.reader_title.as_deref(), Some("Promenade au bord de l’eau"));
        assert_eq!(r.excerpt, "Le récit commence ici. Quelques mots.");
        assert!(r.blocks.iter().any(|b| matches!(b, Block::Heading { text, .. } if text == "Le retour")));
    }

    #[test]
    fn ordre_du_document() {
        let r = reading_of("Avant.\n![[Photos/a.jpg]]\nAprès.\n\n### 17:20\n\nAutre moment.\n![Une lumière](Photos/b.png)");
        assert_eq!(types(&r.blocks), ["paragraph", "image", "paragraph", "time", "paragraph", "image"]);
        assert!(matches!(&r.blocks[5], Block::Image { caption, .. } if caption == "Une lumière"));
    }

    #[test]
    fn modele_vide() {
        let raw = "\u{feff}---\r\ndate: <% tp.file.title %>\r\nhumeur:\r\n---\r\n<< [[<% moment() %>|Hier]] >>\r\n### Un Petit bonheur\r\n\r\n### En vrac\r\n";
        let r = reading_of(raw);
        assert!(r.empty && r.blocks.is_empty());
        assert_eq!(r.title, "Une journée à compléter");
    }

    #[test]
    fn rubrique_renseignee() {
        let r = reading_of("### Un Petit bonheur\n\nLe soleil dans la cuisine.\n\n### En vrac\n");
        assert_eq!(r.title, "Le soleil dans la cuisine.");
        let texts: Vec<_> = r.blocks.iter().filter_map(Block::text).collect();
        assert_eq!(texts, ["Un Petit bonheur", "Le soleil dans la cuisine."]);
    }

    #[test]
    fn photo_seule() {
        let r = reading_of("![[Photos/a.jpg]]");
        assert!(!r.empty);
        assert_eq!(r.title, "Un moment en photo");
    }

    #[test]
    fn html_et_liens_distants() {
        let raw = "Un récit.\n<img src=\"https://exemple.invalid/a.jpg\" onerror=\"x()\">\n![secret](https://exemple.invalid/b.jpg)\n![x](data:image/png;base64,abc)\n![x](//exemple.invalid/c.jpg)";
        let r = reading_of(raw);
        assert!(!r.blocks.iter().any(|b| matches!(b, Block::Image { .. })));
        assert!(!r.blocks.iter().any(|b| b.text().is_some_and(|t| t.contains("<img"))));
        assert_eq!(r.title, "Un récit.");
    }

    #[test]
    fn code_et_marqueurs() {
        let raw = "<!-- carnet-mobile:capture:test -->\n### 14:30\n\nUne journée.\n~~~dataview\n![[code.png]]\n~~~\n<!-- fin -->";
        assert_eq!(types(&reading_of(raw).blocks), ["time", "paragraph"]);
        assert!(local_images(raw).is_empty());
        let r = reading_of("### 14:30\n\n### En vrac\n\n### 18:20\n\nUn instant à garder.");
        assert_eq!(r.title, "Un instant à garder.");
        assert_eq!(types(&r.blocks), ["time", "paragraph"]);
    }

    #[test]
    fn titre_long_coupe() {
        let raw = format!("Un chemin tranquille {}", "qui traverse les bois ".repeat(15));
        let r = reading_of(&raw);
        assert!(r.title.chars().count() <= 90 && r.title.ends_with('…'));
        assert!(!r.excerpt.is_empty());
        assert_eq!(r.blocks[0], Block::Paragraph(raw.trim().to_string()));
    }

    #[test]
    fn images_dedupliquees_pour_apercu() {
        let raw = "![[Photos/été.jpg|200]]\nUne pause.\n![Le retour](<Photos/été.jpg>)";
        assert_eq!(local_images(raw), vec!["Photos/été.jpg"]);
        assert_eq!(reading_of(raw).blocks.iter().filter(|b| matches!(b, Block::Image { .. })).count(), 2);
    }

    #[test]
    fn lieu_hors_du_texte() {
        let raw = "### 10:30\n\nAu parc.\n\n![[Photos/a.jpg]]\n\n[Lieu](geo:50.84661,4.35279)\n\n### 15:00\n\nLe soir.\n";
        let r = reading_of(raw);
        let places: Vec<_> = r.blocks.iter().filter(|b| matches!(b, Block::Place { .. })).collect();
        assert_eq!(places.len(), 1);
        assert!(!plain_body(raw).contains("geo"));
        assert_eq!(r.title, "Au parc.");
    }

    #[test]
    fn crlf_et_proprietes() {
        let raw = "---\r\ntags: journal\r\nhumeur: Joyeux\r\n---\r\nUne ligne.\r\n";
        assert_eq!(reading_of(raw).title, "Une ligne.");
    }
}
