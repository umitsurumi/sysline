#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Chinese,
}

impl Language {
    pub fn detect() -> Self {
        Self::from_environment(|name| std::env::var(name).ok())
    }

    fn from_environment(mut read: impl FnMut(&str) -> Option<String>) -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|name| read(name).filter(|value| !value.is_empty()))
            .unwrap_or_default();
        match locale.split(['_', '-', '.', '@']).next() {
            Some(code) if code.eq_ignore_ascii_case("zh") => Self::Chinese,
            _ => Self::English,
        }
    }

    pub fn text(self, english: &'static str, chinese: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::Chinese => chinese,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Language::{self, Chinese, English};

    #[test]
    fn recognizes_chinese_locale_variants_and_falls_back_to_english() {
        for locale in [
            "zh",
            "zh_CN.UTF-8",
            "zh_TW",
            "zh-Hans-CN",
            "ZH_hk.utf8@variant",
        ] {
            assert_eq!(
                Language::from_environment(|name| (name == "LANG").then(|| locale.to_string())),
                Chinese,
                "{locale}"
            );
        }
        for locale in [
            "",
            "C",
            "C.UTF-8",
            "POSIX",
            "en_US.UTF-8",
            "fr_FR.UTF-8",
            "zhx_CN",
        ] {
            assert_eq!(
                Language::from_environment(|name| (name == "LANG").then(|| locale.to_string())),
                English,
                "{locale}"
            );
        }
        assert_eq!(Language::from_environment(|_| None), English);
    }

    #[test]
    fn respects_locale_priority_and_skips_empty_values() {
        for (all, messages, lang, expected) in [
            (Some("C"), Some("zh_CN"), Some("zh_CN"), English),
            (Some("zh_CN"), Some("en_US"), Some("en_US"), Chinese),
            (None, Some("en_US"), Some("zh_CN"), English),
            (Some(""), Some("zh_CN"), Some("en_US"), Chinese),
            (Some(""), Some(""), Some("zh_CN"), Chinese),
            (Some("de_DE"), Some("zh_CN"), Some("zh_CN"), English),
        ] {
            assert_eq!(
                Language::from_environment(|name| {
                    match name {
                        "LC_ALL" => all,
                        "LC_MESSAGES" => messages,
                        "LANG" => lang,
                        _ => None,
                    }
                    .map(str::to_owned)
                }),
                expected,
                "LC_ALL={all:?}, LC_MESSAGES={messages:?}, LANG={lang:?}"
            );
        }
    }
}
