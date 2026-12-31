//! Language codes and names. Speech uses ISO 639 codes; `pt-BR` exists only as a translation target.

/// Offered as subtitle languages, most spoken first: (code, name in the language itself).
pub const TARGETS: &[(&str, &str)] = &[
    ("en", "English"),
    ("zh", "中文"),
    ("hi", "हिन्दी"),
    ("es", "Español"),
    ("ar", "العربية"),
    ("fr", "Français"),
    ("bn", "বাংলা"),
    ("pt-BR", "Português (Brasil)"),
    ("ru", "Русский"),
    ("id", "Bahasa Indonesia"),
    ("ur", "اردو"),
    ("de", "Deutsch"),
    ("ja", "日本語"),
    ("vi", "Tiếng Việt"),
    ("tr", "Türkçe"),
    ("ko", "한국어"),
    ("it", "Italiano"),
    ("fa", "فارسی"),
    ("ta", "தமிழ்"),
    ("th", "ไทย"),
    ("pl", "Polski"),
    ("uk", "Українська"),
    ("nl", "Nederlands"),
    ("ro", "Română"),
    ("el", "Ελληνικά"),
    ("cs", "Čeština"),
    ("sv", "Svenska"),
    ("hu", "Magyar"),
    ("he", "עברית"),
    ("da", "Dansk"),
    ("fi", "Suomi"),
    ("no", "Norsk"),
    ("sk", "Slovenčina"),
    ("bg", "Български"),
    ("hr", "Hrvatski"),
    ("sr", "Српски"),
];

/// Spoken languages that are not in `TARGETS`.
const OTHERS: &[(&str, &str)] = &[
    ("pt", "Português"),
    ("af", "Afrikaans"),
    ("am", "አማርኛ"),
    ("as", "অসমীয়া"),
    ("az", "Azərbaycanca"),
    ("ba", "Башҡортса"),
    ("be", "Беларуская"),
    ("bs", "Bosanski"),
    ("et", "Eesti"),
    ("gu", "ગુજરાતી"),
    ("hy", "Հայերեն"),
    ("is", "Íslenska"),
    ("ka", "ქართული"),
    ("kk", "Қазақша"),
    ("kn", "ಕನ್ನಡ"),
    ("ku", "Kurdî"),
    ("ky", "Кыргызча"),
    ("lo", "ລາວ"),
    ("lt", "Lietuvių"),
    ("lv", "Latviešu"),
    ("mk", "Македонски"),
    ("ml", "മലയാളം"),
    ("mn", "Монгол"),
    ("mr", "मराठी"),
    ("ms", "Bahasa Melayu"),
    ("my", "မြန်မာ"),
    ("or", "ଓଡ଼ିଆ"),
    ("pa", "ਪੰਜਾਬੀ"),
    ("si", "සිංහල"),
    ("sl", "Slovenščina"),
    ("sq", "Shqip"),
    ("te", "తెలుగు"),
    ("tg", "Тоҷикӣ"),
    ("tk", "Türkmençe"),
    ("tt", "Татарча"),
    ("uz", "Oʻzbekcha"),
    ("yue", "粵語"),
];

/// Heard by the speech models but unknown to the universal translator.
const NOT_TRANSLATED: &[&str] = &["as", "ku", "ky", "te", "tg", "tk", "tt"];

/// `pt-BR` -> `pt`, `zh_CN.UTF-8` -> `zh`.
pub fn base(code: &str) -> &str {
    code.split(['-', '_', '.', '@']).next().unwrap_or(code)
}

pub fn name(code: &str) -> &str {
    TARGETS.iter().chain(OTHERS).find(|l| l.0 == code).map_or(code, |l| l.1)
}

/// The target that best matches what the person typed or their locale (`pt`, `pt_BR.UTF-8`, `PT-br`...).
pub fn target(code: &str) -> Option<&'static str> {
    let b = base(code).to_lowercase();
    TARGETS.iter().map(|l| l.0).find(|t| base(t) == b)
}

pub fn can_translate(source: &str) -> bool {
    !NOT_TRANSLATED.contains(&source)
}

/// Two-letter form of a tag found in media files (`por`, `pt-BR` -> `pt`).
fn short(tag: &str) -> String {
    const THREE: &[(&str, &str)] = &[
        ("por", "pt"),
        ("spa", "es"),
        ("eng", "en"),
        ("fre", "fr"),
        ("fra", "fr"),
        ("ger", "de"),
        ("deu", "de"),
        ("ita", "it"),
        ("jpn", "ja"),
        ("kor", "ko"),
        ("chi", "zh"),
        ("zho", "zh"),
        ("rus", "ru"),
        ("ara", "ar"),
        ("hin", "hi"),
        ("ben", "bn"),
        ("urd", "ur"),
        ("ind", "id"),
        ("vie", "vi"),
        ("tur", "tr"),
        ("per", "fa"),
        ("fas", "fa"),
        ("tam", "ta"),
        ("tha", "th"),
        ("pol", "pl"),
        ("ukr", "uk"),
        ("dut", "nl"),
        ("nld", "nl"),
        ("rum", "ro"),
        ("ron", "ro"),
        ("gre", "el"),
        ("ell", "el"),
        ("cze", "cs"),
        ("ces", "cs"),
        ("swe", "sv"),
        ("hun", "hu"),
        ("heb", "he"),
        ("dan", "da"),
        ("fin", "fi"),
        ("nor", "no"),
        ("nob", "no"),
        ("slo", "sk"),
        ("slk", "sk"),
        ("bul", "bg"),
        ("hrv", "hr"),
        ("srp", "sr"),
    ];
    let b = base(tag).to_lowercase();
    THREE.iter().find(|(t, _)| *t == b).map_or(b, |(_, c)| c.to_string())
}

/// Whether two tags mean the same language, regardless of country.
pub fn same(a: &str, b: &str) -> bool {
    short(a) == short(b)
}

pub fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_else(crate::os::locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_target_from_locale() {
        assert_eq!(target("pt_BR.UTF-8"), Some("pt-BR"));
        assert_eq!(target("pt"), Some("pt-BR"));
        assert_eq!(target("de_AT@euro"), Some("de"));
        assert_eq!(target("C.UTF-8"), None);
        assert_eq!(target(""), None);
    }

    #[test]
    fn matches_media_tags() {
        assert!(same("por", "pt-BR") && same("pt-BR", "pt") && same("eng", "en") && same("ja", "ja") && same("pt-BR", "por"));
        assert!(!same("eng", "es") && !same("und", "en"));
    }

    #[test]
    fn codes_are_unique() {
        let mut v: Vec<_> = TARGETS.iter().chain(OTHERS).map(|l| l.0).collect();
        v.sort();
        let n = v.len();
        v.dedup();
        assert_eq!(n, v.len());
    }
}
