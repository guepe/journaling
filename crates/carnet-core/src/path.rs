use crate::day::valid_day;

const BLOCKED: [&str; 4] = [".obsidian", ".git", ".delta", ".trash"];

#[derive(Debug, PartialEq, Eq)]
pub struct PathError(pub &'static str);

/// Chemin relatif au coffre, séparateur `/`, sans dossier protégé ni traversée.
pub fn safe_path(value: &str, allow_empty: bool) -> Result<String, PathError> {
    let path = value.trim().trim_end_matches('/');
    if path.is_empty() && allow_empty {
        return Ok(String::new());
    }
    if path.is_empty() || path.starts_with('/') || path.contains('\\') || path.chars().any(|c| c == ':' || c < ' ') {
        return Err(PathError("Choisir un chemin relatif au coffre."));
    }
    if path.split('/').any(|p| p.is_empty() || p == "." || p == ".." || BLOCKED.contains(&p.to_lowercase().as_str())) {
        return Err(PathError("Chemin protégé ou traversée de dossier refusée."));
    }
    Ok(path.to_string())
}

pub fn note_path(folder: &str, day: &str) -> Result<String, PathError> {
    if !valid_day(day) {
        return Err(PathError("Date invalide."));
    }
    let folder = safe_path(folder, true)?;
    Ok(if folder.is_empty() { format!("{day}.md") } else { format!("{folder}/{day}.md") })
}

/// Jour d'une note directement dans `folder` (ni sous-dossier ni dossier voisin).
pub fn day_from_path(path: &str, folder: &str) -> Option<String> {
    let folder = safe_path(folder, true).ok()?;
    let name = if folder.is_empty() { path } else { path.strip_prefix(&format!("{folder}/"))? };
    let day = name.strip_suffix(".md")?;
    valid_day(day).then(|| day.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: &str = "2026-12-12";

    #[test]
    fn dossier_exact() {
        let note = format!("Journal/{DAY}.md");
        assert_eq!(day_from_path(&note, "Journal").as_deref(), Some(DAY));
        assert_eq!(day_from_path(&format!("JournalBis/{DAY}.md"), "Journal"), None);
        assert_eq!(day_from_path(&format!("Journal/2026/{DAY}.md"), "Journal"), None);
        assert_eq!(day_from_path(&format!("{DAY}.md"), "").as_deref(), Some(DAY));
    }

    #[test]
    fn chemins_refuses() {
        for p in ["/Journal", "../Journal", "a/../b", "a/.obsidian/b", "C:\\Journal", "a//b", ".git/x", "a/.delta/x"] {
            assert!(safe_path(p, false).is_err(), "{p}");
        }
        assert_eq!(note_path("Mon carnet/Notes", DAY).unwrap(), format!("Mon carnet/Notes/{DAY}.md"));
        assert_eq!(note_path("", DAY).unwrap(), format!("{DAY}.md"));
        assert!(note_path("Journal", "2026-02-30").is_err());
    }
}
