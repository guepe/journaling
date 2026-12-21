//! Bloc d'un moment et ajout en fin de note. Port fidèle de `blockOf`, `appendCapture` et
//! `validateOperation` : la sortie doit être identique, au caractère près, à l'extension 0.11.2.
use crate::day::valid_day;
use crate::path::safe_path;
use crate::place::{Place, place_line, valid_place};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_PHOTOS: usize = 20;
pub const CAPTURE_PREFIX: &str = "<!-- carnet-mobile:capture:";

pub fn marker(id: &str) -> String {
    format!("{CAPTURE_PREFIX}{id} -->")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoPlan {
    pub path: String,
    pub hash: String,
}

/// Opération en attente : ce que dit le reçu d'enregistrement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operation {
    pub id: String,
    pub day: String,
    #[serde(rename = "notePath")]
    pub note_path: String,
    pub text: String,
    pub time: String,
    #[serde(default)]
    pub photos: Vec<PhotoPlan>,
    #[serde(default, rename = "allowCreate")]
    pub allow_create: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
}

pub fn valid_id(id: &str) -> bool {
    (8..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn is_hex_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn is_image_name(name: &str) -> bool {
    let n = name.to_lowercase();
    ["jpg", "jpeg", "png", "gif", "webp", "heic", "heif"].iter().any(|e| n.ends_with(&format!(".{e}")))
}

pub fn validate_operation(op: &Operation) -> Result<(), String> {
    let bad = |m: &str| Err(m.to_string());
    let b = op.time.as_bytes();
    if !valid_id(&op.id) || !valid_day(&op.day) || b.len() != 5 || b[2] != b':' || !b.iter().enumerate().all(|(i, c)| i == 2 || c.is_ascii_digit())
    {
        return bad("Ajout en attente invalide. Ne pas le rejouer automatiquement.");
    }
    safe_path(&op.note_path, false).map_err(|e| e.0.to_string())?;
    if !(op.note_path.ends_with(&format!("/{}.md", op.day)) || op.note_path == format!("{}.md", op.day)) {
        return bad("Cible de reprise incohérente.");
    }
    if op.photos.len() > MAX_PHOTOS {
        return bad("Liste de photos invalide.");
    }
    for p in &op.photos {
        safe_path(&p.path, false).map_err(|_| "Chemin de photo invalide.".to_string())?;
        if !is_image_name(&p.path) {
            return bad("Chemin de photo invalide.");
        }
        if !is_hex_hash(&p.hash) {
            return bad("Empreinte de photo invalide.");
        }
    }
    if op.photos.iter().map(|p| &p.path).collect::<HashSet<_>>().len() != op.photos.len() {
        return bad("Chemin de photo en double.");
    }
    if op.text.trim().is_empty() && op.photos.is_empty() {
        return bad("Une capture vide ne peut pas être enregistrée.");
    }
    if op.place.as_ref().is_some_and(|p| !valid_place(p)) {
        return bad("Lieu invalide.");
    }
    Ok(())
}

pub fn block_of(op: &Operation, image_links: &[String]) -> Result<String, String> {
    let mut out = format!("{}\n### {}\n\n", marker(&op.id), op.time);
    if !op.text.trim().is_empty() {
        out.push_str(op.text.trim());
        out.push_str("\n\n");
    }
    for link in image_links.iter().filter(|l| !l.is_empty()) {
        out.push_str(link);
        out.push_str("\n\n");
    }
    if let Some(p) = &op.place {
        out.push_str(&place_line(p).map_err(str::to_string)?);
        out.push_str("\n\n");
    }
    out.push_str(&format!("<!-- /carnet-mobile:capture:{} -->\n", op.id));
    Ok(out)
}

/// Ajout seulement : ni interprétation ni modification du contenu antérieur.
/// Si le marqueur d'ouverture est déjà là, la note est rendue telle quelle.
pub fn append_capture(current: &str, op: &Operation, image_links: &[String]) -> Result<String, String> {
    if current.contains(&marker(&op.id)) {
        return Ok(current.to_string());
    }
    let sep = if current.is_empty() {
        ""
    } else if current.ends_with("\n\n") {
        ""
    } else if current.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    Ok(format!("{current}{sep}{}", block_of(op, image_links)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn op(extra: impl FnOnce(&mut Operation)) -> Operation {
        let mut o = Operation {
            id: "abcdefgh-1".into(),
            day: "2026-12-14".into(),
            note_path: "Journal/2026-12-14.md".into(),
            text: "Au parc.".into(),
            time: "10:30".into(),
            photos: vec![],
            allow_create: false,
            place: None,
        };
        extra(&mut o);
        o
    }

    #[test]
    fn format_du_bloc() {
        let o = op(|o| o.place = Some(Place { lat: 50.846612, lon: 4.352791 }));
        let b = block_of(&o, &["![[a.jpg]]".into(), "![[a-2.jpg]]".into()]).unwrap();
        assert_eq!(
            b,
            "<!-- carnet-mobile:capture:abcdefgh-1 -->\n### 10:30\n\nAu parc.\n\n![[a.jpg]]\n\n![[a-2.jpg]]\n\n[Lieu](geo:50.84661,4.35279)\n\n<!-- /carnet-mobile:capture:abcdefgh-1 -->\n"
        );
        let sans = block_of(&op(|_| {}), &[]).unwrap();
        assert!(!sans.contains("geo:") && !sans.contains("![["));
    }

    #[test]
    fn separateur_selon_la_fin_de_note() {
        let o = op(|_| {});
        let bloc = block_of(&o, &[]).unwrap();
        assert_eq!(append_capture("", &o, &[]).unwrap(), bloc);
        assert_eq!(append_capture("A\n\n", &o, &[]).unwrap(), format!("A\n\n{bloc}"));
        assert_eq!(append_capture("A\n", &o, &[]).unwrap(), format!("A\n\n{bloc}"));
        assert_eq!(append_capture("A", &o, &[]).unwrap(), format!("A\n\n{bloc}"));
    }

    #[test]
    fn ajout_seulement_et_idempotent() {
        let original = "---\nhumeur: calme\nénergie: 4\n---\n\nTexte déjà présent.\n";
        let o = op(|o| o.text = "Deuxième ligne".into());
        let une = append_capture(original, &o, &[]).unwrap();
        assert!(une.starts_with(original));
        assert!(une.contains("### 10:30\n\nDeuxième ligne"));
        assert_eq!(append_capture(&une, &o, &[]).unwrap(), une, "même id : rien n'est réécrit");
        let autre = op(|o| o.id = "abcdefgh-2".into());
        let deux = append_capture(&une, &autre, &[]).unwrap();
        assert!(deux.starts_with(&une));
        assert_eq!(deux.matches(CAPTURE_PREFIX).count(), 2);
    }

    #[test]
    fn texte_rogne_et_photo_seule() {
        let b = block_of(&op(|o| o.text = "  \n Texte \n ".into()), &[]).unwrap();
        assert!(b.contains("### 10:30\n\nTexte\n\n<!--"));
        let photo = PhotoPlan { path: "Photos/a.png".into(), hash: "a".repeat(64) };
        assert!(validate_operation(&op(|o| { o.text = " ".into(); o.photos = vec![photo.clone()]; })).is_ok());
        assert!(validate_operation(&op(|o| o.text = " ".into())).is_err());
    }

    #[test]
    fn validation_des_recus() {
        assert!(validate_operation(&op(|_| {})).is_ok());
        assert!(validate_operation(&op(|o| o.id = "../mauvais".into())).is_err());
        assert!(validate_operation(&op(|o| o.note_path = ".obsidian/2026-12-14.md".into())).is_err());
        assert!(validate_operation(&op(|o| o.note_path = "Journal/2026-12-15.md".into())).is_err());
        assert!(validate_operation(&op(|o| o.time = "9:5".into())).is_err());
        assert!(validate_operation(&op(|o| o.place = Some(Place { lat: 95.0, lon: 0.0 }))).is_err());
        let good = PhotoPlan { path: "Photos/a.png".into(), hash: "a".repeat(64) };
        for photos in [
            vec![good.clone(), good.clone()],
            vec![PhotoPlan { path: "../x.png".into(), ..good.clone() }],
            vec![PhotoPlan { hash: "z".into(), ..good.clone() }],
            vec![PhotoPlan { path: "Photos/a.exe".into(), ..good.clone() }],
        ] {
            assert!(validate_operation(&op(|o| o.photos = photos)).is_err());
        }
        let beaucoup = (0..21).map(|i| PhotoPlan { path: format!("Photos/{i}.png"), hash: "a".repeat(64) }).collect();
        assert!(validate_operation(&op(|o| o.photos = beaucoup)).is_err());
    }

    #[test]
    fn recu_json_compatible_avec_l_extension() {
        let o = op(|o| o.place = Some(Place { lat: 1.5, lon: 2.5 }));
        let json = serde_json::to_string(&o).unwrap();
        assert!(json.contains("\"notePath\"") && json.contains("\"allowCreate\""));
        assert_eq!(serde_json::from_str::<Operation>(&json).unwrap(), o);
    }
}
