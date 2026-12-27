//! Languages by name: a Bible's language code, in words.

/// Every ISO 639 language and ISO 3166 region name, keyed by code (regions
/// as "R" + code), so the catalogue never shows a bare code.
fn iso_names() -> &'static std::collections::HashMap<&'static str, &'static str> {
    static T: std::sync::OnceLock<std::collections::HashMap<&str, &str>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        include_str!("lang_names.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .collect()
    })
}

/// "en" → "English", "zh-Hant" → "中文 (Traditional)", "pt-BR" →
/// "Português (Brazil)". The big languages in their own words.
pub fn lang_name(code: &str) -> String {
    let mut parts = code.split(['-', '_']);
    let base = parts.next().unwrap_or(code).to_ascii_lowercase();
    let own = match base.as_str() {
        "en" => Some("English"),
        "de" => Some("Deutsch"),
        "es" => Some("Español"),
        "fr" => Some("Français"),
        "nl" => Some("Nederlands"),
        "pt" => Some("Português"),
        "it" => Some("Italiano"),
        "ru" => Some("Русский"),
        "zh" => Some("中文"),
        "ko" => Some("한국어"),
        "ja" => Some("日本語"),
        "ar" => Some("العربية"),
        "sw" => Some("Kiswahili"),
        "he" => Some("Hebrew"),
        "el" => Some("Greek"),
        _ => None,
    };
    let names = iso_names();
    let mut name = match own.or_else(|| names.get(base.as_str()).copied()) {
        Some(n) => n.to_string(),
        None => format!("Other ({code})"),
    };
    let extra: Vec<String> = parts
        .filter_map(|t| match t {
            "Hans" => Some("Simplified".to_string()),
            "Hant" => Some("Traditional".to_string()),
            "Latn" => Some("Latin script".to_string()),
            "Cyrl" => Some("Cyrillic".to_string()),
            "Arab" => Some("Arabic script".to_string()),
            "Deva" => Some("Devanagari".to_string()),
            "Grek" => Some("Greek script".to_string()),
            "Hebr" => Some("Hebrew script".to_string()),
            "Ethi" => Some("Ethiopic".to_string()),
            "Syrc" => Some("Syriac script".to_string()),
            t if t.len() == 2 => names
                .get(format!("R{}", t.to_ascii_uppercase()).as_str())
                .map(|r| r.to_string()),
            _ => None,
        })
        .collect();
    if !extra.is_empty() {
        name = format!("{name} ({})", extra.join(", "));
    }
    name
}
