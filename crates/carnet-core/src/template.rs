use crate::day::parse;

/// Remplace `{{date}}`, `{{title}}`, `{{time}}` et `{{date:FORMAT}}` (YYYY YY MM M DD D
/// et séparateurs) comme le module Notes quotidiennes ; le reste (Templater compris) est
/// copié tel quel.
pub fn render_template(template: &str, day: &str, time: &str) -> Result<String, &'static str> {
    let (y, m, d) = parse(day).ok_or("Date invalide.")?;
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        match tail.find("}}") {
            Some(end) => {
                let whole = &tail[..end + 2];
                out.push_str(&token(&whole[2..whole.len() - 2], whole, day, time, (y, m, d)));
                rest = &tail[end + 2..];
            }
            None => {
                out.push_str(tail);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

fn token(inner: &str, whole: &str, day: &str, time: &str, (y, m, d): (i32, u32, u32)) -> String {
    if inner.contains('{') || inner.contains('}') {
        return whole.into();
    }
    let (name, pattern) = match inner.split_once(':') {
        Some((n, p)) => (n.trim(), Some(p)),
        None => (inner.trim(), None),
    };
    match (name.to_lowercase().as_str(), pattern) {
        ("title", _) => day.into(),
        ("time", None) => time.into(),
        ("date", None) => day.into(),
        ("date", Some(p)) => {
            let p = p.trim();
            if !p.is_empty() && p.chars().all(|c| "YMD-/. ".contains(c)) { format(p, y, m, d) } else { whole.into() }
        }
        _ => whole.into(),
    }
}

fn format(p: &str, y: i32, m: u32, d: u32) -> String {
    let mut out = String::new();
    let mut s = p;
    while !s.is_empty() {
        let (text, n) = if s.starts_with("YYYY") {
            (format!("{y:04}"), 4)
        } else if s.starts_with("YY") {
            (format!("{:02}", y % 100), 2)
        } else if s.starts_with("MM") {
            (format!("{m:02}"), 2)
        } else if s.starts_with('M') {
            (m.to_string(), 1)
        } else if s.starts_with("DD") {
            (format!("{d:02}"), 2)
        } else if s.starts_with('D') {
            (d.to_string(), 1)
        } else {
            let c = s.chars().next().unwrap();
            (c.to_string(), c.len_utf8())
        };
        out.push_str(&text);
        s = &s[n..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_du_module() {
        assert_eq!(render_template("# {{title}} {{date}} {{time}}", "2026-12-14", "08:05").unwrap(), "# 2026-12-14 2026-12-14 08:05");
        assert_eq!(render_template("{{date:DD/MM/YYYY}} {{ date:YY-M-D }}", "2026-03-04", "00:00").unwrap(), "04/03/2026 26-3-4");
        assert_eq!(
            render_template("{{date:dddd D MMMM}} {{time:HH}}", "2026-03-04", "00:00").unwrap(),
            "{{date:dddd D MMMM}} {{time:HH}}"
        );
        assert!(render_template("x", "2026-02-30", "00:00").is_err());
    }

    #[test]
    fn templater_intact() {
        let real = "---\ndate created: <% tp.file.title %>\ntags: journal\nhumeur: \nénergie: \n---\n\n### Un Petit bonheur\n\n### En vrac\n";
        assert_eq!(render_template(real, "2026-12-14", "00:00").unwrap(), real);
    }
}
