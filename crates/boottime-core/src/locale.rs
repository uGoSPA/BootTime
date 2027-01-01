//! Single-source locale catalog, BCP-47 tag parsing, fallback chains, and formatting metadata
//! shared across BootTime core, app orchestration, and CLI crates.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Text reading direction associated with a [`Locale`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextDirection {
    Ltr,
    Rtl,
}

/// Canonical supported locales across BootTime Rust crates.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum Locale {
    #[default]
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

/// Static display and formatting metadata for a supported [`Locale`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocaleMeta {
    pub locale: Locale,
    pub code: &'static str,
    pub native_name: &'static str,
    pub direction: TextDirection,
    pub seconds_unit: &'static str,
    pub list_separator: &'static str,
}

/// Ordered catalog of all supported locales.
pub const SUPPORTED_LOCALES: &[LocaleMeta] = &[
    LocaleMeta {
        locale: Locale::EnUs,
        code: "en-US",
        native_name: "English",
        direction: TextDirection::Ltr,
        seconds_unit: " s",
        list_separator: ", ",
    },
    LocaleMeta {
        locale: Locale::ZhCn,
        code: "zh-CN",
        native_name: "简体中文",
        direction: TextDirection::Ltr,
        seconds_unit: " 秒",
        list_separator: "、",
    },
];

const FALLBACK_EN_US: &[Locale] = &[Locale::EnUs];
const FALLBACK_ZH_CN: &[Locale] = &[Locale::ZhCn, Locale::EnUs];

impl Locale {
    /// Returns the canonical BCP-47 language tag (e.g. `"en-US"`, `"zh-CN"`).
    pub const fn code(self) -> &'static str {
        self.meta().code
    }

    /// Returns static metadata for this locale from [`SUPPORTED_LOCALES`].
    pub const fn meta(self) -> &'static LocaleMeta {
        match self {
            Self::EnUs => &SUPPORTED_LOCALES[0],
            Self::ZhCn => &SUPPORTED_LOCALES[1],
        }
    }

    /// Returns the text direction for this locale.
    pub const fn direction(self) -> TextDirection {
        self.meta().direction
    }

    /// Returns the ordered lookup chain ending in [`Locale::EnUs`].
    pub const fn fallback_chain(self) -> &'static [Locale] {
        match self {
            Self::EnUs => FALLBACK_EN_US,
            Self::ZhCn => FALLBACK_ZH_CN,
        }
    }

    /// Parses a BCP-47 or POSIX locale string (e.g. `"zh"`, `"zh-CN"`, `"zh_CN.UTF-8"`,
    /// `"en-GB"`) into a supported [`Locale`], returning `None` when unrecognized.
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        // Strip POSIX encoding (`.UTF-8`) and modifier (`@euro`) suffixes before matching.
        let base = trimmed
            .split(['.', '@'])
            .next()
            .unwrap_or("")
            .trim()
            .replace('_', "-")
            .to_ascii_lowercase();
        if base.is_empty() || base == "c" || base == "posix" {
            return None;
        }
        if base == "zh" || base.starts_with("zh-") {
            return Some(Self::ZhCn);
        }
        if base == "en" || base.starts_with("en-") {
            return Some(Self::EnUs);
        }
        None
    }

    /// Parses `raw` into a supported [`Locale`], falling back to [`Locale::EnUs`].
    pub fn from_tag_or_default(raw: &str) -> Self {
        Self::parse(raw).unwrap_or_default()
    }

    /// Detects the active locale from `LC_ALL`, `LC_MESSAGES`, or `LANG`, defaulting to
    /// [`Locale::EnUs`].
    pub fn detect_from_env() -> Self {
        Self::detect_from_env_vars(|key| std::env::var(key).ok())
    }

    /// Deterministic helper backing [`Locale::detect_from_env`] for unit testing.
    pub fn detect_from_env_vars<F>(mut get_var: F) -> Self
    where
        F: FnMut(&str) -> Option<String>,
    {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Some(val) = get_var(key) {
                let trimmed = val.trim();
                let base = trimmed.split(['.', '@']).next().unwrap_or("").trim();
                if base.is_empty()
                    || base.eq_ignore_ascii_case("c")
                    || base.eq_ignore_ascii_case("posix")
                {
                    continue;
                }
                return Self::from_tag_or_default(trimmed);
            }
        }
        Self::default()
    }

    /// Formats a millisecond duration in seconds using this locale's localized seconds unit.
    pub fn format_seconds(self, ms: u64) -> String {
        let secs = ms as f64 / 1000.0;
        format!("{secs:.1}{}", self.meta().seconds_unit)
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for Locale {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            let supported = SUPPORTED_LOCALES
                .iter()
                .map(|m| m.code)
                .collect::<Vec<_>>()
                .join(", ");
            format!("unsupported locale `{s}` (supported: {supported})")
        })
    }
}
