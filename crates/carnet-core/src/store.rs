//! Écritures sur disque : fichier temporaire + `fsync` + renommage, reçu d'enregistrement,
//! copie exclusive des photos (empreinte SHA-256), création de la note du jour.
//!
//! Ordre imposé (cahier § 4.6) : reçu → photos → bloc dans la note → effacement du reçu.
//! Au démarrage, un reçu restant se reprend sans doublon : le marqueur de la note fait foi.
use crate::capture::{MAX_PHOTOS, Operation, PhotoPlan, append_capture, marker, valid_id, validate_operation};
use crate::path::note_path;
use crate::place::Place;
use crate::template::render_template;
use crate::vault::Vault;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const RECEIPT: &str = "pending.json";

pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_file_name(format!(".{}.tmp-{}", path.file_name().unwrap().to_string_lossy(), std::process::id()));
    let result = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// 32 caractères hexadécimaux aléatoires (identifiant d'idempotence).
pub fn new_id() -> String {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).expect("lecture de /dev/urandom");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Clone)]
pub struct PhotoInput {
    pub ext: String,
    pub bytes: Vec<u8>,
}

/// JPEG et PNG au socle ; les autres formats images sont conservés tels quels.
pub fn image_extension(name: &str) -> Result<String, String> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => Ok("jpg".into()),
        "png" | "webp" | "gif" | "heic" | "heif" => Ok(ext),
        _ => Err("Choisir une image JPEG ou PNG, ou un format lisible par cet appareil.".into()),
    }
}

#[derive(Debug, Default, Clone)]
pub struct CaptureInput {
    pub day: String,
    pub time: String,
    pub text: String,
    pub draft_id: Option<String>,
    pub photos: Vec<PhotoInput>,
    pub place: Option<Place>,
    pub allow_create: bool,
}

#[derive(Debug, PartialEq)]
pub struct Saved {
    pub path: String,
    pub recovered: bool,
}

pub fn pending(data: &Path) -> Result<Option<Operation>, String> {
    match fs::read(data.join(RECEIPT)) {
        Ok(raw) => {
            let op: Operation = serde_json::from_slice(&raw).map_err(|_| "Ajout en attente invalide. Ne pas le rejouer automatiquement.")?;
            validate_operation(&op)?;
            Ok(Some(op))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn clear_pending(data: &Path, id: &str) -> Result<(), String> {
    match pending(data)? {
        Some(op) if op.id != id => Err("Le reçu a changé ; aucune suppression effectuée.".into()),
        _ => match fs::remove_file(data.join(RECEIPT)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        },
    }
}

fn io_err(what: &str, e: io::Error) -> String {
    format!("{what} : {e}")
}

/// Crée la note du jour depuis le modèle, de façon exclusive (si un autre appareil l'a créée
/// entre-temps, on ajoute à son fichier).
pub fn ensure_note(vault: &Vault, rel: &str, day: &str, time: &str) -> Result<(), String> {
    let path = vault.root.join(rel);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| io_err("Dossier du journal", e))?;
    }
    let content = match vault.daily_template() {
        Some(t) => render_template(&t, day, time).map_err(str::to_string)?,
        None => String::new(),
    };
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut f) => {
            f.write_all(content.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| io_err("Création de la note", e))
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(io_err("Création de la note", e)),
    }
}

fn plan_photo_path(vault: &Vault, name: &str) -> String {
    let folder = vault.attachment_folder();
    let join = |n: &str| if folder.is_empty() { n.to_string() } else { format!("{folder}/{n}") };
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut candidate = join(name);
    let mut i = 1;
    while vault.root.join(&candidate).exists() {
        candidate = join(&format!("{stem}-dup{i}.{ext}"));
        i += 1;
    }
    candidate
}

/// Le bloc déjà écrit sous cet identifiant est-il celui que l'on s'apprête à enregistrer ?
fn same_moment(note: &str, id: &str, input: &CaptureInput) -> bool {
    if !input.photos.is_empty() {
        return false;
    }
    let Some(start) = note.find(&marker(id)) else { return false };
    let block = &note[start..];
    let end = block.find(&format!("<!-- /carnet-mobile:capture:{id}")).unwrap_or(block.len());
    block[..end].contains(input.text.trim())
}

/// Étape 1 : prépare l'opération et écrit le reçu. Rien n'est encore modifié dans le coffre.
pub fn begin(vault: &Vault, data: &Path, input: &CaptureInput) -> Result<Operation, String> {
    let rel = note_path(&vault.folder, &input.day).map_err(|e| e.0.to_string())?;
    let exists = vault.root.join(&rel).exists();
    if !exists && !input.allow_create {
        return Err("Crée d’abord la note du jour avec ton flux habituel Notes quotidiennes / Templater, puis réessaie. Le brouillon est conservé.".into());
    }
    if input.text.trim().is_empty() && input.photos.is_empty() {
        return Err("Ajoute du texte ou une photo.".into());
    }
    if input.photos.len() > MAX_PHOTOS {
        return Err(format!("Au plus {MAX_PHOTOS} photos par moment."));
    }
    let mut id = input.draft_id.clone().unwrap_or_else(new_id);
    if !valid_id(&id) {
        return Err("Identifiant de brouillon invalide.".into());
    }
    // Reprise d'un ajout déjà fait (même texte, sans photo) : le marqueur suffit, rien n'est réécrit.
    // Mais un identifiant déjà présent avec un contenu différent est un NOUVEAU moment : lui donner
    // l'ancien identifiant le ferait taire sans rien enregistrer (texte ou photos perdus).
    if exists {
        let current = fs::read_to_string(vault.root.join(&rel)).map_err(|e| io_err("Lecture de la note", e))?;
        if current.contains(&marker(&id)) && !same_moment(&current, &id, input) {
            id = new_id();
        }
    }
    let mut photos: Vec<PhotoPlan> = Vec::new();
    for (i, p) in input.photos.iter().enumerate() {
        let suffix = if i == 0 { String::new() } else { format!("-{}", i + 1) };
        let name = format!("carnet-{}-{}{}.{}", input.day, id, suffix, p.ext);
        let mut path = plan_photo_path(vault, &name);
        while photos.iter().any(|q| q.path == path) {
            path.push_str("-x");
        }
        photos.push(PhotoPlan { path, hash: sha256_hex(&p.bytes) });
    }
    let op = Operation {
        id,
        day: input.day.clone(),
        note_path: rel,
        text: input.text.clone(),
        time: input.time.clone(),
        photos,
        allow_create: !exists && input.allow_create,
        place: input.place,
    };
    validate_operation(&op)?;
    let json = serde_json::to_vec(&op).map_err(|e| e.to_string())?;
    write_atomic(&data.join(RECEIPT), &json).map_err(|e| io_err("Écriture du reçu", e))?;
    Ok(op)
}

/// Étapes 2 à 4 : photos, bloc dans la note, effacement du reçu. Reprenable à volonté.
pub fn finish(vault: &Vault, data: &Path, op: &Operation, offered: &[PhotoInput]) -> Result<Saved, String> {
    validate_operation(op)?;
    let note = vault.root.join(&op.note_path);
    if note.exists() {
        let existing = fs::read_to_string(&note).map_err(|e| io_err("Lecture de la note", e))?;
        if existing.contains(&marker(&op.id)) {
            clear_pending(data, &op.id)?;
            return Ok(Saved { path: op.note_path.clone(), recovered: true });
        }
    } else if op.allow_create {
        ensure_note(vault, &op.note_path, &op.day, &op.time)?;
    } else {
        return Err("La note cible a disparu. Aucune recréation automatique ; le reçu est conservé.".into());
    }
    let mut links = Vec::new();
    for photo in &op.photos {
        let target = vault.root.join(&photo.path);
        if target.exists() {
            let bytes = fs::read(&target).map_err(|e| io_err("Lecture de la photo", e))?;
            if sha256_hex(&bytes) != photo.hash {
                return Err("Un fichier différent occupe le chemin de la photo. Aucun écrasement effectué ; le reçu est conservé.".into());
            }
        } else {
            if offered.is_empty() {
                return Err(if op.photos.len() > 1 {
                    "Rechoisis les mêmes photos pour reprendre cet ajout. Le texte en attente est conservé."
                } else {
                    "Rechoisis la même photo pour reprendre cet ajout. Le texte en attente est conservé."
                }
                .into());
            }
            let Some(found) = offered.iter().find(|o| sha256_hex(&o.bytes) == photo.hash) else {
                return Err("Une photo manque ou diffère de celles de l’ajout en attente. Choisis les originales.".into());
            };
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir).map_err(|e| io_err("Dossier des photos", e))?;
            }
            let mut f = OpenOptions::new().write(true).create_new(true).open(&target).map_err(|e| io_err("Copie de la photo", e))?;
            f.write_all(&found.bytes).and_then(|_| f.sync_all()).map_err(|e| io_err("Copie de la photo", e))?;
        }
        links.push(format!("![[{}]]", photo.path.rsplit('/').next().unwrap_or(&photo.path)));
    }
    // Relecture juste avant l'écriture : on ne réécrit jamais une version en cache.
    let current = fs::read_to_string(&note).map_err(|e| io_err("Lecture de la note", e))?;
    let next = append_capture(&current, op, &links)?;
    if next != current {
        write_atomic(&note, next.as_bytes()).map_err(|e| io_err("Écriture de la note", e))?;
    }
    clear_pending(data, &op.id)?;
    Ok(Saved { path: op.note_path.clone(), recovered: false })
}

/// Enregistre un moment. Un reçu déjà présent est repris tel quel : texte et date figés.
pub fn save(vault: &Vault, data: &Path, input: &CaptureInput) -> Result<Saved, String> {
    match pending(data)? {
        Some(op) => finish(vault, data, &op, &input.photos),
        None => {
            let op = begin(vault, data, input)?;
            finish(vault, data, &op, &input.photos)
        }
    }
}

pub fn data_file(data: &Path, name: &str) -> PathBuf {
    data.join(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CAPTURE_PREFIX;

    const DAY: &str = "2026-12-12";
    const NOTE: &str = "Journal/2026-12-12.md";
    const ORIGINAL: &str = "---\nhumeur: calme\nénergie: 4\nétranger: [un, deux]\n---\n\nTexte déjà présent.\n";
    const TEMPLATE: &str = "---\ndate created: <% tp.file.title %>\ntags: journal\nhumeur: \nénergie: \n---\n\n### Un Petit bonheur\n\n### En vrac\n";

    struct Env {
        root: PathBuf,
        data: PathBuf,
        vault: Vault,
    }
    fn env(name: &str, with_note: bool) -> Env {
        let base = std::env::temp_dir().join(format!("carnet-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (root, data) = (base.join("coffre"), base.join("data"));
        fs::create_dir_all(root.join("Journal")).unwrap();
        fs::create_dir_all(root.join("Photos")).unwrap();
        fs::create_dir_all(root.join("templates")).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::write(root.join("templates/Daily Template.md"), TEMPLATE).unwrap();
        if with_note {
            fs::write(root.join(NOTE), ORIGINAL).unwrap();
        }
        let vault = Vault::new(&root, "Journal");
        Env { root, data, vault }
    }
    fn input(text: &str) -> CaptureInput {
        CaptureInput { day: DAY.into(), time: "14:30".into(), text: text.into(), ..Default::default() }
    }
    fn png(n: u8) -> PhotoInput {
        PhotoInput { ext: "png".into(), bytes: vec![137, 80, 78, 71, n] }
    }
    fn note(e: &Env) -> String {
        fs::read_to_string(e.root.join(NOTE)).unwrap()
    }
    fn receipt_exists(e: &Env) -> bool {
        e.data.join(RECEIPT).exists()
    }

    #[test]
    fn ajout_preserve_le_contenu_et_efface_le_recu() {
        let e = env("a", true);
        save(&e.vault, &e.data, &input("Deuxième ligne")).unwrap();
        let n = note(&e);
        assert!(n.starts_with(ORIGINAL));
        assert!(n.contains("### 14:30\n\nDeuxième ligne"));
        assert!(!receipt_exists(&e));
        save(&e.vault, &e.data, &input("Troisième")).unwrap();
        assert_eq!(note(&e).matches(CAPTURE_PREFIX).count(), 2, "deux captures, un seul fichier");
        assert_eq!(fs::read_dir(e.root.join("Journal")).unwrap().count(), 1);
    }

    #[test]
    fn capture_vide_refusee_sans_recu() {
        let e = env("b", true);
        assert!(save(&e.vault, &e.data, &input("  ")).unwrap_err().contains("texte ou une photo"));
        assert!(!receipt_exists(&e));
        assert_eq!(note(&e), ORIGINAL);
    }

    #[test]
    fn note_absente_pas_de_creation_implicite() {
        let e = env("c", false);
        assert!(save(&e.vault, &e.data, &input("x")).unwrap_err().contains("Crée d’abord"));
        assert!(!e.root.join(NOTE).exists() && !receipt_exists(&e));
    }

    #[test]
    fn creation_depuis_le_modele_avec_templater_intact() {
        let e = env("d", false);
        save(&e.vault, &e.data, &CaptureInput { allow_create: true, ..input("Premier moment") }).unwrap();
        let n = note(&e);
        assert!(n.starts_with(TEMPLATE), "modèle copié tel quel, instructions Templater non exécutées");
        assert!(n.contains("Premier moment"));
    }

    #[test]
    fn jetons_du_module_notes_quotidiennes() {
        let e = env("e", false);
        fs::write(e.root.join("templates/Daily Template.md"), "# {{date:DD/MM/YYYY}} {{time}}\n").unwrap();
        save(&e.vault, &e.data, &CaptureInput { allow_create: true, ..input("x") }).unwrap();
        assert!(note(&e).starts_with("# 12/12/2026 14:30\n"));
    }

    #[test]
    fn reprise_apres_panne_avant_l_ajout_un_seul_bloc() {
        let e = env("f", true);
        let op = begin(&e.vault, &e.data, &input("Texte figé")).unwrap();
        assert!(receipt_exists(&e) && note(&e) == ORIGINAL);
        // Le formulaire suivant ne remplace pas le reçu : texte et date figés.
        save(&e.vault, &e.data, &CaptureInput { day: "2026-12-13".into(), ..input("Ne doit pas remplacer") }).unwrap();
        let n = note(&e);
        assert!(n.contains("Texte figé") && !n.contains("Ne doit pas"));
        assert_eq!(n.matches(&marker(&op.id)).count(), 1);
        assert!(!receipt_exists(&e));
    }

    #[test]
    fn ajout_reussi_mais_recu_reste_pas_de_doublon() {
        let e = env("g", true);
        let op = begin(&e.vault, &e.data, &input("Une fois")).unwrap();
        finish(&e.vault, &e.data, &op, &[]).unwrap();
        // Simule un effacement du reçu qui a échoué : le reçu revient, le marqueur fait foi.
        write_atomic(&e.data.join(RECEIPT), &serde_json::to_vec(&op).unwrap()).unwrap();
        let before = note(&e);
        let r = save(&e.vault, &e.data, &input("Autre texte ignoré")).unwrap();
        assert!(r.recovered);
        assert_eq!(note(&e), before);
        assert!(!receipt_exists(&e));
    }

    #[test]
    fn identifiant_du_brouillon_reutilise() {
        let e = env("h", true);
        let id = Some("restored-00000001".to_string());
        save(&e.vault, &e.data, &CaptureInput { draft_id: id.clone(), ..input("Une") }).unwrap();
        let before = note(&e);
        save(&e.vault, &e.data, &CaptureInput { draft_id: id, ..input("Une") }).unwrap();
        assert_eq!(note(&e), before);
        assert!(save(&e.vault, &e.data, &CaptureInput { draft_id: Some("../mauvais".into()), ..input("x") }).is_err());
    }

    #[test]
    fn identifiant_reutilise_avec_un_autre_contenu_ne_fait_pas_taire_l_ajout() {
        // Régression : brouillon fantôme au même identifiant qu'un moment déjà enregistré, puis photo ajoutée.
        let e = env("p", true);
        let id = Some("e5df09d9d0407ed72b3f1d8d16db462e".to_string());
        save(&e.vault, &e.data, &CaptureInput { draft_id: id.clone(), ..input("la vie est") }).unwrap();
        // Même texte, avec une photo : ce n'est pas la même capture.
        save(&e.vault, &e.data, &CaptureInput { draft_id: id.clone(), photos: vec![png(7)], ..input("la vie est") }).unwrap();
        let n = note(&e);
        assert_eq!(n.matches(CAPTURE_PREFIX).count(), 2, "deux moments distincts");
        assert!(n.contains("![[carnet-2026-12-12-"));
        assert_eq!(fs::read_dir(e.root.join("Photos")).unwrap().count(), 1, "la photo est bien copiée");
        // Autre texte sous le même identifiant : nouveau moment aussi.
        save(&e.vault, &e.data, &CaptureInput { draft_id: id.clone(), ..input("un autre texte") }).unwrap();
        assert_eq!(note(&e).matches(CAPTURE_PREFIX).count(), 3);
        // Exactement la première capture rejouée (même texte, sans photo) : toujours idempotente.
        let before = note(&e);
        let r = save(&e.vault, &e.data, &CaptureInput { draft_id: id, ..input("la vie est") }).unwrap();
        assert!(r.recovered);
        assert_eq!(note(&e), before);
    }

    #[test]
    fn photos_copie_exclusive_reprise_et_liens() {
        let e = env("i", true);
        let photos = vec![png(1), png(2), png(3)];
        let op = begin(&e.vault, &e.data, &CaptureInput { photos: photos.clone(), ..input("Une balade") }).unwrap();
        // Échec avant toute copie, puis reprise sans photo : on redemande les mêmes.
        assert!(finish(&e.vault, &e.data, &op, &[]).unwrap_err().contains("Rechoisis les mêmes photos"));
        // Reprise avec les photos dans un autre ordre : retrouvées par empreinte.
        let mut autre = photos.clone();
        autre.reverse();
        finish(&e.vault, &e.data, &op, &autre).unwrap();
        let n = note(&e);
        let names: Vec<_> = op.photos.iter().map(|p| p.path.rsplit('/').next().unwrap().to_string()).collect();
        assert_eq!(names[0], format!("carnet-{DAY}-{}.png", op.id));
        assert_eq!(names[1], format!("carnet-{DAY}-{}-2.png", op.id));
        assert!(n.find(&names[0]).unwrap() < n.find(&names[1]).unwrap() && n.find(&names[1]).unwrap() < n.find(&names[2]).unwrap());
        for p in &op.photos {
            assert!(e.root.join(&p.path).is_file() && p.path.starts_with("Photos/"));
        }
        assert_eq!(n.matches(&marker(&op.id)).count(), 1);
    }

    #[test]
    fn mauvaise_photo_ou_collision_jamais_ecrasee() {
        let e = env("j", true);
        let op = begin(&e.vault, &e.data, &CaptureInput { photos: vec![png(1)], ..input("x") }).unwrap();
        assert!(finish(&e.vault, &e.data, &op, &[png(9)]).unwrap_err().contains("diffère"));
        assert_eq!(note(&e), ORIGINAL);
        fs::write(e.root.join(&op.photos[0].path), b"autre chose").unwrap();
        assert!(finish(&e.vault, &e.data, &op, &[png(1)]).unwrap_err().contains("Aucun écrasement"));
        assert_eq!(fs::read(e.root.join(&op.photos[0].path)).unwrap(), b"autre chose");
        assert_eq!(note(&e), ORIGINAL);
        // Une nouvelle capture dont le nom existe déjà reçoit un autre nom, sans écraser.
        let again = begin(&e.vault, &e.data.join("autre"), &CaptureInput {
            photos: vec![png(1)], draft_id: Some(op.id.clone()), ..input("y") }).unwrap();
        assert_ne!(again.photos[0].path, op.photos[0].path);
    }

    #[test]
    fn note_supprimee_entre_deux_tentatives() {
        let e = env("k", true);
        let op = begin(&e.vault, &e.data, &input("x")).unwrap();
        fs::remove_file(e.root.join(NOTE)).unwrap();
        assert!(finish(&e.vault, &e.data, &op, &[]).unwrap_err().contains("disparu"));
        assert!(!e.root.join(NOTE).exists() && receipt_exists(&e));
    }

    #[test]
    fn recu_malforme_refuse_avant_toute_mutation() {
        let e = env("l", true);
        fs::write(e.data.join(RECEIPT), r#"{"id":"bad"}"#).unwrap();
        assert!(save(&e.vault, &e.data, &input("x")).is_err());
        assert_eq!(note(&e), ORIGINAL);
        fs::write(e.data.join(RECEIPT), "pas du json").unwrap();
        assert!(pending(&e.data).is_err());
    }

    #[test]
    fn lieu_dans_le_recu_puis_dans_la_note() {
        let e = env("m", true);
        save(&e.vault, &e.data, &CaptureInput { place: Some(Place { lat: 48.85837, lon: 2.29448 }), ..input("Ici.") }).unwrap();
        assert!(note(&e).contains("Ici.\n\n[Lieu](geo:48.85837,2.29448)"));
    }

    #[test]
    fn reglages_obsidian_lus() {
        let e = env("n", true);
        fs::create_dir_all(e.root.join(".obsidian")).unwrap();
        fs::write(e.root.join(".obsidian/app.json"), r#"{"attachmentFolderPath":"Médias/Photos/"}"#).unwrap();
        fs::write(e.root.join(".obsidian/daily-notes.json"), r#"{"folder":"/Journal/","template":"templates/Daily Template.md"}"#).unwrap();
        assert_eq!(e.vault.attachment_folder(), "Médias/Photos");
        assert_eq!(e.vault.daily_template().as_deref(), Some(TEMPLATE));
        let sans = env("o", true);
        assert_eq!(sans.vault.attachment_folder(), "Photos");
    }

    #[test]
    fn identifiants_aleatoires_et_valides() {
        let (a, b) = (new_id(), new_id());
        assert_ne!(a, b);
        assert!(a.len() == 32 && valid_id(&a));
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(image_extension("IMG_1.JPEG").unwrap(), "jpg");
        assert!(image_extension("virus.exe").is_err());
    }
}
