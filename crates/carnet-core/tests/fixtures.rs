//! Lit le coffre fictif `fixtures/coffre` (généré par scripts/make_fixtures.py).
use carnet_core::reading::{Block, local_images, reading_of};
use carnet_core::vault::Vault;
use std::path::PathBuf;

fn vault() -> Vault {
    Vault::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/coffre"), "Journal")
}

#[test]
fn toutes_les_notes_se_lisent_et_les_photos_se_resolvent() {
    let v = vault();
    let days = v.days();
    assert!(days.len() >= 40, "{} journées", days.len());
    assert!(days.windows(2).all(|w| w[0] > w[1]), "tri décroissant");
    assert!(!days.iter().any(|d| d.contains(' ')), "copie de conflit exclue");
    for day in &days {
        let raw = v.read_note(day).unwrap();
        let r = reading_of(&raw);
        assert!(!r.title.is_empty());
        for target in local_images(&raw) {
            assert!(v.resolve_image(&target).is_some(), "{day}: {target}");
        }
    }
}

#[test]
fn cas_particuliers() {
    let v = vault();
    // Modèle Templater brut : pas de faux souvenir, aucune instruction visible.
    let r = reading_of(&v.read_note("2026-12-19").unwrap());
    assert!(r.empty && r.title == "Une journée à compléter");
    // Note écrite à la main : image à légende, code masqué, liens en texte.
    let raw = v.read_note("2026-12-17").unwrap();
    let r = reading_of(&raw);
    assert_eq!(r.reader_title.as_deref(), Some("Une note écrite à la main"));
    assert_eq!(local_images(&raw), ["Photos/fictif-03.png"]);
    assert!(!format!("{:?}", r.blocks).contains("ne-doit-pas"));
    assert!(r.blocks.iter().any(|b| matches!(b, Block::Paragraph(t) if t.contains("alias") && t.contains("lien"))));
}
