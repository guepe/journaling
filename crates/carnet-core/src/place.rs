#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
}

pub fn valid_place(p: &Place) -> bool {
    p.lat.is_finite() && p.lon.is_finite() && p.lat.abs() <= 90.0 && p.lon.abs() <= 180.0 && !(p.lat == 0.0 && p.lon == 0.0)
}

/// `[Lieu](geo:50.63107,5.57477)`, 5 décimales, point décimal.
pub fn place_line(p: &Place) -> Result<String, &'static str> {
    if !valid_place(p) {
        return Err("Lieu invalide.");
    }
    Ok(format!("[Lieu](geo:{:.5},{:.5})", p.lat, p.lon))
}

/// Ligne seule `[libellé](geo:lat,lon)` → (libellé, lieu).
pub fn place_of_line(line: &str) -> Option<(String, Place)> {
    let line = line.trim();
    let rest = line.strip_prefix('[')?;
    let close = rest.find(']')?;
    let label = &rest[..close];
    if label.len() > 80 || label.contains('\n') {
        return None;
    }
    let coords = rest[close + 1..].strip_prefix("(geo:")?.strip_suffix(')')?;
    let (a, b) = coords.split_once(',')?;
    let (lat, lon) = (num(a)?, num(b)?);
    let place = Place { lat, lon };
    valid_place(&place).then(|| (if label.trim().is_empty() { "Lieu".into() } else { label.trim().to_string() }, place))
}

fn num(s: &str) -> Option<f64> {
    let s = s.trim();
    let digits = s.strip_prefix('-').unwrap_or(s);
    let (int, frac) = digits.split_once('.').map_or((digits, None), |(i, f)| (i, Some(f)));
    let ok = (1..=3).contains(&int.len())
        && int.bytes().all(|c| c.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|c| c.is_ascii_digit()));
    if ok { s.parse().ok() } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecriture_cinq_decimales() {
        assert_eq!(place_line(&Place { lat: 50.846612, lon: 4.352791 }).unwrap(), "[Lieu](geo:50.84661,4.35279)");
        assert!(place_line(&Place { lat: 95.0, lon: 0.0 }).is_err());
    }

    #[test]
    fn lecture() {
        let (label, p) = place_of_line("[Plage](geo:43.3, 5.37)").unwrap();
        assert_eq!((label.as_str(), p.lat, p.lon), ("Plage", 43.3, 5.37));
        assert!(place_of_line("Voir [ici](geo:0,0)").is_none());
        assert!(place_of_line("[x](geo:0,0)").is_none());
        assert!(place_of_line("[x](geo:200,1)").is_none());
        assert_eq!(place_of_line("[](geo:50.1,4.2)").unwrap().0, "Lieu");
    }
}
