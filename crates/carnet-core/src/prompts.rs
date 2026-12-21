//! Questions pour aider à écrire : une par jour, stable, « Une autre question » au choix.
use crate::day::valid_day;

pub const PROMPTS: [&str; 15] = [
    "Un petit bonheur à garder aujourd’hui ?",
    "Qu’est-ce qui t’a fait sourire ?",
    "Qu’as-tu appris aujourd’hui ?",
    "Une rencontre ou une conversation à retenir ?",
    "Qu’est-ce qui t’a surpris ?",
    "Pour quoi te sens-tu reconnaissant aujourd’hui ?",
    "Un moment où tu as pris le temps ?",
    "Qu’aimerais-tu te rappeler de cette journée dans un an ?",
    "Qu’est-ce qui t’a demandé de l’énergie, et qu’est-ce qui t’en a donné ?",
    "Un lieu, une lumière, une odeur de la journée ?",
    "Qu’as-tu fait juste pour toi ?",
    "Une chose que tu ferais autrement ?",
    "De quoi es-tu fier, même un peu ?",
    "Une pensée qui t’a accompagné aujourd’hui ?",
    "Qu’est-ce qui t’attend demain et te fait envie ?",
];

pub fn prompt_for(day: &str, offset: i64) -> Option<&'static str> {
    if !valid_day(day) {
        return None;
    }
    let n = day.split('-').fold(7i64, |a, p| a * 31 + p.parse::<i64>().unwrap_or(0));
    let len = PROMPTS.len() as i64;
    Some(PROMPTS[((n + offset) % len + len).rem_euclid(len) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_par_jour_stable_et_tournante() {
        assert_eq!(prompt_for("2026-12-14", 0), prompt_for("2026-12-14", 0));
        assert_ne!(prompt_for("2026-12-14", 1), prompt_for("2026-12-14", 0));
        let vues: std::collections::HashSet<_> = (0..15).map(|i| prompt_for("2026-12-14", i)).collect();
        assert_eq!(vues.len(), 15);
        assert_eq!(prompt_for("2026-12-14", -1), prompt_for("2026-12-14", 14));
        assert_eq!(prompt_for("pas-une-date", 0), None);
    }
}
