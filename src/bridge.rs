//! Pont Rust ↔ QML : le QML demande, le cœur lit le coffre, les réponses sont du JSON.
use carnet_core::draft::{self, Draft, DraftPhoto};
use carnet_core::prompts::prompt_for;
use carnet_core::reading::{Block, local_images, plain_body, reading_of};
use carnet_core::store::{self, CaptureInput};
use carnet_core::tags::{tags_in_text, tags_of, toggle_tag};
use carnet_core::vault::Vault;
use cpp::cpp;
use qmetaobject::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

cpp! {{
    #include <QtCore/QStandardPaths>
}}

const FOLDER: &str = "Journal";

/// `~/.local/share/<appid>/coffre`, ou `CARNET_COFFRE` (développement sur ordinateur).
fn vault_root() -> PathBuf {
    if let Ok(p) = std::env::var("CARNET_COFFRE") {
        return PathBuf::from(p);
    }
    let base: QString = unsafe {
        cpp!([] -> QString as "QString" { return QStandardPaths::writableLocation(QStandardPaths::AppDataLocation); })
    };
    PathBuf::from(base.to_string()).join("coffre")
}

/// Dossier de données de l'application (brouillon, reçu), hors du coffre et jamais synchronisé.
fn data_root() -> PathBuf {
    if let Ok(p) = std::env::var("CARNET_DONNEES") {
        return PathBuf::from(p);
    }
    let base: QString = unsafe {
        cpp!([] -> QString as "QString" { return QStandardPaths::writableLocation(QStandardPaths::AppDataLocation); })
    };
    PathBuf::from(base.to_string())
}

/// `file:///a%20b.jpg` ou chemin brut → chemin.
fn path_of(url: &str) -> PathBuf {
    let raw = url.strip_prefix("file://").unwrap_or(url);
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], raw.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    PathBuf::from(String::from_utf8_lossy(&out).to_string())
}

fn photos_json(photos: &[DraftPhoto]) -> Vec<Value> {
    let data = data_root();
    photos
        .iter()
        .map(|p| json!({ "hash": p.hash, "ext": p.ext, "url": file_url(&draft::photo_file(&data, p)) }))
        .collect()
}

fn parse_photos(json: &str) -> Vec<DraftPhoto> {
    serde_json::from_str(json).unwrap_or_default()
}

/// URL `file://` avec les caractères spéciaux (espaces, accents, #, %) encodés.
fn file_url(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[derive(QObject, Default)]
pub struct Carnet {
    base: qt_base_class!(trait QObject),
    vault: RefCell<Option<Vault>>,
    vault_path: qt_method!(fn(&self) -> QString),
    list_days: qt_method!(fn(&self, offset: i32, limit: i32) -> QString),
    read_day: qt_method!(fn(&self, day: QString) -> QString),
    search: qt_method!(fn(&self, query: QString) -> QString),
    refresh: qt_method!(fn(&self)),
    load_draft: qt_method!(fn(&self, target_day: QString) -> QString),
    save_draft: qt_method!(fn(&self, id: QString, text: QString, day: QString, mode: QString, photos: QString) -> bool),
    add_photo: qt_method!(fn(&self, url: QString) -> QString),
    remove_photo: qt_method!(fn(&self, hash: QString, ext: QString)),
    clear_draft: qt_method!(fn(&self)),
    save_moment: qt_method!(fn(&self, id: QString, text: QString, day: QString, time: QString, photos: QString) -> QString),
    pending: qt_method!(fn(&self) -> QString),
    retry_pending: qt_method!(fn(&self) -> QString),
    toggle_tag: qt_method!(fn(&self, text: QString, tag: QString) -> QString),
    tags_in: qt_method!(fn(&self, text: QString) -> QString),
    popular_tags: qt_method!(fn(&self) -> QString),
    prompt_for: qt_method!(fn(&self, day: QString, offset: i32) -> QString),
}

impl Carnet {
    fn with_vault<T>(&self, f: impl FnOnce(&Vault) -> T) -> T {
        let mut slot = self.vault.borrow_mut();
        let vault = slot.get_or_insert_with(|| Vault::new(vault_root(), FOLDER));
        f(vault)
    }

    fn vault_path(&self) -> QString {
        self.with_vault(|v| v.root.to_string_lossy().to_string().into())
    }

    fn refresh(&self) {
        self.with_vault(|v| v.refresh());
    }

    fn item(v: &Vault, day: &str, raw: &str) -> Value {
        let r = reading_of(raw);
        let thumb = local_images(raw).iter().find_map(|t| v.resolve_image(t)).map(|p| file_url(&p));
        json!({ "day": day, "title": r.title, "excerpt": r.excerpt, "thumb": thumb.unwrap_or_default(),
                "tags": tags_of(&r.blocks) })
    }

    fn list_days(&self, offset: i32, limit: i32) -> QString {
        let out = self.with_vault(|v| {
            let days = v.days();
            let items: Vec<Value> = days
                .iter()
                .skip(offset.max(0) as usize)
                .take(limit.max(0) as usize)
                .map(|d| Self::item(v, d, &v.read_note(d).unwrap_or_default()))
                .collect();
            json!({ "total": days.len(), "items": items })
        });
        out.to_string().into()
    }

    fn search(&self, query: QString) -> QString {
        let needle = query.to_string().trim().to_lowercase();
        let out = self.with_vault(|v| {
            let mut items = Vec::new();
            if !needle.is_empty() {
                for d in v.days() {
                    let raw = v.read_note(&d).unwrap_or_default();
                    if plain_body(&raw).to_lowercase().contains(&needle) {
                        items.push(Self::item(v, &d, &raw));
                        if items.len() >= 100 {
                            break;
                        }
                    }
                }
            }
            json!({ "total": items.len(), "items": items })
        });
        out.to_string().into()
    }

    fn read_day(&self, day: QString) -> QString {
        let day = day.to_string();
        let out = self.with_vault(|v| {
            let Ok(raw) = v.read_note(&day) else {
                return json!({ "day": day, "error": "Note introuvable.", "blocks": [] });
            };
            let r = reading_of(&raw);
            let blocks: Vec<Value> = r
                .blocks
                .iter()
                .map(|b| match b {
                    Block::Paragraph(t) => json!({ "type": "paragraph", "text": t }),
                    Block::Heading { level, text } => json!({ "type": "heading", "level": level, "text": text }),
                    Block::Time(t) => json!({ "type": "time", "text": t }),
                    Block::Image { target, caption } => {
                        let src = v.resolve_image(target).map(|p| file_url(&p));
                        json!({ "type": "image", "name": target, "caption": caption, "src": src.unwrap_or_default() })
                    }
                    Block::Place { label, place } => {
                        json!({ "type": "place", "label": label, "lat": place.lat, "lon": place.lon })
                    }
                })
                .collect();
            json!({ "day": day, "title": r.reader_title, "empty": r.empty, "tags": tags_of(&r.blocks), "blocks": blocks })
        });
        out.to_string().into()
    }

    // --- Écrire ---

    /// Brouillon à reprendre, ou un nouveau (identifiant frais). `target_day` vide = aujourd'hui.
    fn load_draft(&self, target_day: QString) -> QString {
        let target = target_day.to_string();
        let out = match draft::load(&data_root()) {
            Some(d) => {
                // Une photo dont le fichier a disparu n'est pas affichée (carré blanc) : on le signale.
                let (here, gone): (Vec<_>, Vec<_>) =
                    d.photos.iter().cloned().partition(|p| draft::photo_file(&data_root(), p).is_file());
                json!({ "id": d.id, "text": d.text, "day": d.day, "mode": d.mode, "restored": true,
                        "photos": photos_json(&here), "lostPhotos": gone.len() })
            }
            None => json!({ "id": store::new_id(), "text": "", "day": target, "photos": [],
                           "mode": if target.is_empty() { "today" } else { "fixed" }, "restored": false }),
        };
        out.to_string().into()
    }

    fn save_draft(&self, id: QString, text: QString, day: QString, mode: QString, photos: QString) -> bool {
        let d = Draft {
            id: id.to_string(),
            text: text.to_string(),
            day: day.to_string(),
            mode: mode.to_string(),
            photos: parse_photos(&photos.to_string()),
        };
        draft::save(&data_root(), &d).is_ok()
    }

    /// Importe une photo choisie dans le sélecteur système : seuls les fichiers choisis sont lus.
    fn add_photo(&self, url: QString) -> QString {
        let path = path_of(&url.to_string());
        let result = (|| {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let ext = store::image_extension(&name)?;
            if std::fs::metadata(&path).map_err(|_| "Cette photo n’est pas lisible.".to_string())?.len() > draft::MAX_PHOTO_BYTES as u64 {
                return Err("Cette photo dépasse 25 Mo.".to_string());
            }
            let bytes = std::fs::read(&path).map_err(|_| "Cette photo n’est pas lisible.".to_string())?;
            draft::add_photo(&data_root(), &bytes, &ext)
        })();
        match result {
            Ok(p) => json!({ "ok": true, "photo": photos_json(&[p])[0] }),
            Err(e) => json!({ "ok": false, "error": e }),
        }
        .to_string()
        .into()
    }

    fn remove_photo(&self, hash: QString, ext: QString) {
        draft::remove_photo(&data_root(), &DraftPhoto { hash: hash.to_string(), ext: ext.to_string() });
    }

    fn clear_draft(&self) {
        let _ = draft::clear(&data_root());
    }

    fn outcome(result: Result<store::Saved, String>, day: &str) -> QString {
        match result {
            Ok(s) => {
                let _ = draft::clear(&data_root());
                json!({ "ok": true, "day": day, "recovered": s.recovered, "path": s.path })
            }
            Err(e) => json!({ "ok": false, "error": e }),
        }
        .to_string()
        .into()
    }

    /// Enregistre un moment : reçu, ajout à la note du jour (créée depuis le modèle si besoin).
    fn save_moment(&self, id: QString, text: QString, day: QString, time: QString, photos: QString) -> QString {
        let photos = match draft::read_photos(&data_root(), &parse_photos(&photos.to_string())) {
            Ok(p) => p,
            Err(e) => return json!({ "ok": false, "error": e }).to_string().into(),
        };
        let input = CaptureInput {
            photos,
            day: day.to_string(),
            time: time.to_string(),
            text: text.to_string(),
            draft_id: Some(id.to_string()).filter(|s| !s.is_empty()),
            allow_create: true,
            ..Default::default()
        };
        let result = self.with_vault(|v| store::save(v, &data_root(), &input));
        self.refresh();
        Self::outcome(result, &input.day)
    }

    /// Ajout interrompu, à reprendre (jamais rejoué automatiquement).
    fn pending(&self) -> QString {
        match store::pending(&data_root()) {
            Ok(Some(op)) => json!({ "pending": true, "day": op.day, "text": op.text, "photos": op.photos.len() }),
            Ok(None) => json!({ "pending": false }),
            Err(e) => json!({ "pending": false, "error": e }),
        }
        .to_string()
        .into()
    }

    fn retry_pending(&self) -> QString {
        let day = store::pending(&data_root()).ok().flatten().map(|o| o.day).unwrap_or_default();
        // Si le reçu attend des photos pas encore copiées, on propose celles du brouillon.
        let offered = draft::load(&data_root()).map(|d| draft::read_photos(&data_root(), &d.photos).unwrap_or_default()).unwrap_or_default();
        let result = self.with_vault(|v| store::save(v, &data_root(), &CaptureInput { photos: offered, ..Default::default() }));
        self.refresh();
        Self::outcome(result, &day)
    }

    fn toggle_tag(&self, text: QString, tag: QString) -> QString {
        match toggle_tag(&text.to_string(), &tag.to_string()) {
            Ok(t) => json!({ "text": t }),
            Err(e) => json!({ "error": e }),
        }
        .to_string()
        .into()
    }

    fn tags_in(&self, text: QString) -> QString {
        json!(tags_in_text(&text.to_string())).to_string().into()
    }

    /// Les 8 étiquettes les plus utilisées du carnet.
    fn popular_tags(&self) -> QString {
        let tags = self.with_vault(|v| {
            let mut counts: Vec<(String, String, usize)> = Vec::new();
            for d in v.days() {
                let raw = v.read_note(&d).unwrap_or_default();
                for t in tags_of(&reading_of(&raw).blocks) {
                    let key = carnet_core::tags::tag_key(&t);
                    match counts.iter_mut().find(|(k, _, _)| *k == key) {
                        Some(c) => c.2 += 1,
                        None => counts.push((key, t, 1)),
                    }
                }
            }
            counts.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
            counts.into_iter().take(8).map(|(_, t, _)| t).collect::<Vec<_>>()
        });
        json!(tags).to_string().into()
    }

    fn prompt_for(&self, day: QString, offset: i32) -> QString {
        prompt_for(&day.to_string(), offset as i64).unwrap_or("").into()
    }
}
