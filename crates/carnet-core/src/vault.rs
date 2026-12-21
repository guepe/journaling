//! Accès en lecture au coffre : liste des journées et résolution des images,
//! comme Obsidian (chemin exact, puis recherche du nom dans le coffre).
use crate::day::valid_day;
use crate::path::{day_from_path, safe_path};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct Vault {
    pub root: PathBuf,
    pub folder: String,
    images: RefCell<Option<HashMap<String, PathBuf>>>,
}

fn is_image(name: &str) -> bool {
    let n = name.to_lowercase();
    [".jpg", ".jpeg", ".png", ".gif", ".webp", ".heic", ".heif"].iter().any(|e| n.ends_with(e))
}

impl Vault {
    pub fn new(root: impl Into<PathBuf>, folder: &str) -> Vault {
        Vault { root: root.into(), folder: folder.to_string(), images: RefCell::new(None) }
    }

    /// Journées triées de la plus récente à la plus ancienne. Les copies de conflit
    /// (`2026-12-18 2.md`, `*.sync-conflict-*`) ne sont pas des journées valides.
    pub fn days(&self) -> Vec<String> {
        let dir = if self.folder.is_empty() { self.root.clone() } else { self.root.join(&self.folder) };
        let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
        let mut days: Vec<String> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter_map(|name| {
                let rel = if self.folder.is_empty() { name } else { format!("{}/{}", self.folder, name) };
                day_from_path(&rel, &self.folder)
            })
            .collect();
        days.sort_unstable_by(|a, b| b.cmp(a));
        days
    }

    pub fn note_file(&self, day: &str) -> Option<PathBuf> {
        if !valid_day(day) {
            return None;
        }
        let rel = crate::path::note_path(&self.folder, day).ok()?;
        Some(self.root.join(rel))
    }

    pub fn read_note(&self, day: &str) -> io::Result<String> {
        let path = self.note_file(day).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "date invalide"))?;
        fs::read_to_string(path)
    }

    /// Dossier des pièces jointes : réglage Obsidian, sinon `Photos` s'il existe, sinon la racine.
    pub fn attachment_folder(&self) -> String {
        let configured = self
            .obsidian_setting("app.json", "attachmentFolderPath")
            .map(|v| v.trim_matches('/').to_string())
            .filter(|v| !v.is_empty() && v != "." && safe_path(v, false).is_ok());
        configured.unwrap_or_else(|| if self.root.join("Photos").is_dir() { "Photos".into() } else { String::new() })
    }

    /// Modèle de la note du jour : réglage Notes quotidiennes, sinon `templates/Daily Template.md`.
    pub fn daily_template(&self) -> Option<String> {
        let from_settings = self.obsidian_setting("daily-notes.json", "template").map(|t| {
            let t = t.trim().trim_start_matches('/').to_string();
            if t.to_lowercase().ends_with(".md") { t } else { format!("{t}.md") }
        });
        let candidates = from_settings.into_iter().chain(["templates/Daily Template.md".to_string()]);
        for rel in candidates {
            if safe_path(&rel, false).is_ok() {
                if let Ok(text) = fs::read_to_string(self.root.join(&rel)) {
                    return Some(text);
                }
            }
        }
        None
    }

    fn obsidian_setting(&self, file: &str, key: &str) -> Option<String> {
        let raw = fs::read_to_string(self.root.join(".obsidian").join(file)).ok()?;
        let json: serde_json::Value = serde_json::from_str(&raw).ok()?;
        json.get(key)?.as_str().map(str::to_string)
    }

    pub fn resolve_image(&self, target: &str) -> Option<PathBuf> {
        if let Ok(rel) = safe_path(target, false) {
            let exact = self.root.join(rel);
            if exact.is_file() {
                return Some(exact);
            }
        }
        let name = target.rsplit('/').next()?.to_lowercase();
        if let Some(found) = self.index().get(&name) {
            return Some(found.clone());
        }
        // Un fichier arrivé depuis la dernière analyse (synchronisation) : on réindexe une fois.
        self.refresh();
        self.index().get(&name).cloned()
    }

    pub fn refresh(&self) {
        *self.images.borrow_mut() = None;
    }

    fn index(&self) -> std::cell::Ref<'_, HashMap<String, PathBuf>> {
        if self.images.borrow().is_none() {
            let mut map = HashMap::new();
            walk(&self.root, &mut map);
            *self.images.borrow_mut() = Some(map);
        }
        std::cell::Ref::map(self.images.borrow(), |m| m.as_ref().unwrap())
    }
}

fn walk(dir: &Path, map: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&path, map),
            Ok(t) if t.is_file() && is_image(&name) => {
                map.entry(name.to_lowercase()).or_insert(path);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("carnet-test-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("Journal")).unwrap();
        fs::create_dir_all(p.join("Photos")).unwrap();
        fs::create_dir_all(p.join(".obsidian")).unwrap();
        p
    }

    #[test]
    fn journees_triees_et_conflits_ignores() {
        let root = temp();
        for n in ["2026-12-18.md", "2026-12-20.md", "2026-12-18 2.md", "2026-12-19.sync-conflict-x.md", "notes.md", "2026-02-30.md"] {
            fs::write(root.join("Journal").join(n), "x").unwrap();
        }
        fs::create_dir(root.join("Journal/2026-12-25.md")).unwrap();
        assert_eq!(Vault::new(&root, "Journal").days(), ["2026-12-20", "2026-12-18"]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn images_comme_obsidian() {
        let root = temp();
        fs::write(root.join("Photos/a.JPG"), "x").unwrap();
        fs::write(root.join(".obsidian/cache.png"), "x").unwrap();
        let v = Vault::new(&root, "Journal");
        assert_eq!(v.resolve_image("Photos/a.JPG"), Some(root.join("Photos/a.JPG")));
        assert_eq!(v.resolve_image("a.jpg"), Some(root.join("Photos/a.JPG")));
        assert_eq!(v.resolve_image("ailleurs/a.jpg"), Some(root.join("Photos/a.JPG")));
        assert_eq!(v.resolve_image("cache.png"), None);
        // Une traversée n'est jamais suivie : seul le nom est cherché, dans le coffre.
        assert_eq!(v.resolve_image("../a.jpg"), Some(root.join("Photos/a.JPG")));
        assert_eq!(v.resolve_image("../../etc/passwd.png"), None);
        fs::write(root.join("Photos/b.png"), "x").unwrap();
        assert_eq!(v.resolve_image("b.png"), Some(root.join("Photos/b.png")));
        let _ = fs::remove_dir_all(root);
    }
}
