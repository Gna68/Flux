use flux::theme::{Theme, ThemeError};

#[test]
fn all_three_themes_exist() {
    assert_eq!(
        Theme::names(),
        vec!["Modern Minimal", "Nordic Dark", "Cyberpunk"]
    );
}

#[test]
fn lookup_is_case_insensitive() {
    for query in [
        "modern minimal",
        "MODERN MINIMAL",
        "Modern Minimal",
        "  modern   minimal ",
    ] {
        assert_eq!(
            Theme::by_name(query).unwrap().name,
            "Modern Minimal",
            "{query}"
        );
    }
    assert_eq!(Theme::by_name("cyberpunk").unwrap().name, "Cyberpunk");
    assert_eq!(Theme::by_name("CYBERPUNK").unwrap().name, "Cyberpunk");
    assert_eq!(Theme::by_name("nordic dark").unwrap().name, "Nordic Dark");
}

#[test]
fn dashes_and_underscores_are_accepted() {
    assert_eq!(Theme::by_name("nordic-dark").unwrap().name, "Nordic Dark");
    assert_eq!(
        Theme::by_name("modern_minimal").unwrap().name,
        "Modern Minimal"
    );
}

#[test]
fn unknown_theme_lists_available_themes() {
    let err = Theme::by_name("Solarized").unwrap_err();
    let ThemeError::Unknown {
        requested,
        available,
    } = &err;
    assert_eq!(requested, "Solarized");
    for name in Theme::names() {
        assert!(available.contains(name));
        assert!(err.to_string().contains(name), "error should list {name}");
    }
}

#[test]
fn next_cycles_through_all_themes_and_wraps() {
    let first = Theme::default_theme();
    let mut theme = first.clone();
    let mut seen = vec![theme.name];
    for _ in 0..Theme::names().len() - 1 {
        theme = theme.next();
        seen.push(theme.name);
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), Theme::names().len());
    assert_eq!(theme.next().name, first.name);
}

#[test]
fn themes_have_distinct_backgrounds() {
    let all = Theme::all();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a.bg, b.bg, "{} and {} look identical", a.name, b.name);
        }
    }
}

#[test]
fn themes_look_clearly_different() {
    use std::collections::HashSet;
    let all = Theme::all();
    let accents: HashSet<_> = all.iter().map(|t| format!("{:?}", t.accent)).collect();
    let borders: HashSet<_> = all.iter().map(|t| format!("{:?}", t.border_type)).collect();
    let keywords: HashSet<_> = all.iter().map(|t| format!("{:?}", t.syn_keyword)).collect();
    assert_eq!(
        accents.len(),
        all.len(),
        "each theme needs its own accent colour"
    );
    assert_eq!(
        borders.len(),
        all.len(),
        "each theme needs its own border style"
    );
    assert_eq!(
        keywords.len(),
        all.len(),
        "each theme needs its own syntax palette"
    );

    // Backgrounds must not be near-identical either.
    fn rgb(c: ratatui::style::Color) -> (i32, i32, i32) {
        match c {
            ratatui::style::Color::Rgb(r, g, b) => (i32::from(r), i32::from(g), i32::from(b)),
            _ => (0, 0, 0),
        }
    }
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let (x, y) = (rgb(a.bg), rgb(b.bg));
            let distance = (x.0 - y.0).abs() + (x.1 - y.1).abs() + (x.2 - y.2).abs();
            assert!(
                distance >= 24,
                "{} and {} backgrounds are too similar ({distance})",
                a.name,
                b.name
            );
        }
    }
}

#[test]
fn syntax_colours_are_distinguishable_from_the_background() {
    for t in Theme::all() {
        for (what, c) in [
            ("keyword", t.syn_keyword),
            ("string", t.syn_string),
            ("comment", t.syn_comment),
            ("number", t.syn_number),
            ("function", t.syn_function),
        ] {
            assert_ne!(c, t.bg, "{}: {what} colour equals the background", t.name);
        }
    }
}
