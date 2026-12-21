//! Brouillon : sauvegardé en continu hors du coffre, repris après fermeture.
use crate::capture::{MAX_PHOTOS, is_hex_hash, valid_id};
use crate::day::valid_day;
use crate::store::{PhotoInput, sha256_hex, write_atomic};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Photo du brouillon : ses octets sont gardés à part, dans `draft/<empreinte>.<ext>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftPhoto {
    pub hash: String,
    pub ext: String,
}

pub const MAX_PHOTO_BYTES: usize = 25 * 1024 * 1024;

fn valid_ext(ext: &str) -> bool {
    matches!(ext, "jpg" | "png" | "gif" | "webp" | "heic" | "heif")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub id: String,
    pub text: String,
    pub day: String,
    /// `today` : suit la date du jour ; `fixed` : journée choisie (ajout à une autre date).
    pub mode: String,
    #[serde(default)]
    pub photos: Vec<DraftPhoto>,
}

impl Draft {
    pub fn valid(&self) -> bool {
        valid_id(&self.id)
            && valid_day(&self.day)
            && (self.mode == "today" || self.mode == "fixed")
            && self.photos.len() <= MAX_PHOTOS
            && self.photos.iter().all(|p| is_hex_hash(&p.hash) && valid_ext(&p.ext))
    }
}

pub fn photo_file(data: &Path, photo: &DraftPhoto) -> PathBuf {
    data.join("draft").join(format!("{}.{}", photo.hash, photo.ext))
}

/// Garde les octets d'une photo choisie et rend son empreinte (la même photo ne fait qu'un fichier).
pub fn add_photo(data: &Path, bytes: &[u8], ext: &str) -> Result<DraftPhoto, String> {
    if !valid_ext(ext) {
        return Err("Choisir une image JPEG ou PNG, ou un format lisible par cet appareil.".into());
    }
    if bytes.is_empty() {
        return Err("Cette image est vide.".into());
    }
    if bytes.len() > MAX_PHOTO_BYTES {
        return Err("Cette photo dépasse 25 Mo.".into());
    }
    let photo = DraftPhoto { hash: sha256_hex(bytes), ext: ext.to_string() };
    let file = photo_file(data, &photo);
    if !file.is_file() {
        write_atomic(&file, bytes).map_err(|e| format!("Copie de la photo : {e}"))?;
    }
    Ok(photo)
}

pub fn remove_photo(data: &Path, photo: &DraftPhoto) {
    let _ = fs::remove_file(photo_file(data, photo));
}

/// Octets des photos du brouillon, dans l'ordre ; l'empreinte est revérifiée à la lecture.
pub fn read_photos(data: &Path, photos: &[DraftPhoto]) -> Result<Vec<PhotoInput>, String> {
    photos
        .iter()
        .map(|p| {
            let bytes = fs::read(photo_file(data, p)).map_err(|_| "Une photo du brouillon est introuvable. Rechoisis-la.".to_string())?;
            if sha256_hex(&bytes) != p.hash {
                return Err("Une photo du brouillon est abîmée. Rechoisis-la.".to_string());
            }
            Ok(PhotoInput { ext: p.ext.clone(), bytes })
        })
        .collect()
}

const FILE: &str = "draft.json";

/// Un brouillon abîmé est ignoré (jamais de reprise automatique d'un fichier invalide).
pub fn load(data: &Path) -> Option<Draft> {
    let draft: Draft = serde_json::from_slice(&fs::read(data.join(FILE)).ok()?).ok()?;
    draft.valid().then_some(draft)
}

pub fn save(data: &Path, draft: &Draft) -> Result<(), String> {
    if !draft.valid() {
        return Err("Brouillon invalide.".into());
    }
    // Un brouillon vide (ni texte ni photo) n'est pas gardé.
    if draft.text.trim().is_empty() && draft.photos.is_empty() {
        return clear(data);
    }
    write_atomic(&data.join(FILE), &serde_json::to_vec(draft).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn clear(data: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(data.join("draft"));
    match fs::remove_file(data.join(FILE)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("carnet-draft-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }
    fn draft(text: &str) -> Draft {
        Draft { id: "abcdefgh-1".into(), text: text.into(), day: "2026-12-14".into(), mode: "today".into(), photos: vec![] }
    }

    #[test]
    fn aller_retour_et_vide() {
        let d = dir("a");
        assert_eq!(load(&d), None);
        save(&d, &draft("Un début")).unwrap();
        assert_eq!(load(&d), Some(draft("Un début")));
        save(&d, &draft("  ")).unwrap();
        assert_eq!(load(&d), None, "un brouillon vide n'est pas gardé");
        clear(&d).unwrap();
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn fichier_abime_ignore() {
        let d = dir("b");
        fs::write(d.join("draft.json"), "{ pas du json").unwrap();
        assert_eq!(load(&d), None);
        fs::write(d.join("draft.json"), r#"{"id":"../x","text":"a","day":"2026-12-14","mode":"today"}"#).unwrap();
        assert_eq!(load(&d), None);
        assert!(save(&d, &Draft { mode: "autre".into(), ..draft("x") }).is_err());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn photos_du_brouillon() {
        let d = dir("c");
        let a = add_photo(&d, &[137, 80, 78, 71, 1], "png").unwrap();
        assert_eq!(add_photo(&d, &[137, 80, 78, 71, 1], "png").unwrap(), a, "même photo, même fichier");
        let b = add_photo(&d, &[255, 216, 255, 2], "jpg").unwrap();
        // Une photo seule suffit à garder le brouillon.
        let dr = Draft { photos: vec![a.clone(), b.clone()], ..draft("") };
        save(&d, &dr).unwrap();
        assert_eq!(load(&d), Some(dr.clone()));
        let lues = read_photos(&d, &dr.photos).unwrap();
        assert_eq!((lues[0].bytes.len(), lues[1].ext.as_str()), (5, "jpg"));
        // Photo abîmée ou disparue : refusée, jamais envoyée dans la note.
        fs::write(photo_file(&d, &a), b"autre").unwrap();
        assert!(read_photos(&d, &[a.clone()]).unwrap_err().contains("abîmée"));
        remove_photo(&d, &b);
        assert!(read_photos(&d, &[b]).unwrap_err().contains("introuvable"));
        assert!(add_photo(&d, b"x", "exe").is_err() && add_photo(&d, b"", "png").is_err());
        assert!(add_photo(&d, &vec![0u8; MAX_PHOTO_BYTES + 1], "png").unwrap_err().contains("25 Mo"));
        clear(&d).unwrap();
        assert!(load(&d).is_none() && !d.join("draft").exists());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn brouillon_aux_photos_invalides_ignore() {
        let d = dir("d");
        let mauvais = Draft { photos: vec![DraftPhoto { hash: "zz".into(), ext: "png".into() }], ..draft("x") };
        assert!(save(&d, &mauvais).is_err());
        let beaucoup = (0..21).map(|i| DraftPhoto { hash: format!("{i:064x}"), ext: "png".into() }).collect();
        assert!(save(&d, &Draft { photos: beaucoup, ..draft("x") }).is_err());
        let _ = fs::remove_dir_all(d);
    }
}
