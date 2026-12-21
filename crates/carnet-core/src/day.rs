/// `AAAA-MM-JJ` avec une vraie date du calendrier.
pub fn valid_day(day: &str) -> bool {
    parse(day).is_some()
}

pub fn parse(day: &str) -> Option<(i32, u32, u32)> {
    let b = day.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return None;
    }
    let (y, m, d): (i32, u32, u32) = (day[..4].parse().ok()?, day[5..7].parse().ok()?, day[8..].parse().ok()?);
    (m >= 1 && m <= 12 && d >= 1 && d <= days_in_month(y, m)).then_some((y, m, d))
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        _ => 28,
    }
}

/// « Ce jour-là » : même jour et même mois, année strictement antérieure.
pub fn is_on_this_day(day: &str, reference: &str) -> bool {
    valid_day(day) && valid_day(reference) && day[..4] < reference[..4] && day[5..] == reference[5..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_calendaire() {
        assert!(valid_day("2024-02-29"));
        for d in ["2026-02-29", "2026-13-01", "2026-12-1", "pas-une-date", ""] {
            assert!(!valid_day(d), "{d}");
        }
    }

    #[test]
    fn ce_jour_la() {
        for y in ["2025", "2020", "1999"] {
            assert!(is_on_this_day(&format!("{y}-12-12"), "2026-12-12"));
        }
        for d in ["2026-12-12", "2027-12-12", "2025-12-11", "2025-11-12", "2025-02-30"] {
            assert!(!is_on_this_day(d, "2026-12-12"), "{d}");
        }
        assert!(is_on_this_day("2024-02-29", "2028-02-29"));
        assert!(!is_on_this_day("2024-02-29", "2027-02-28"));
    }
}
