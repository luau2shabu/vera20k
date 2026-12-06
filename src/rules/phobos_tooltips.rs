//! Phobos extended sidebar tooltips: `uimd.ini [ToolTips]`.
//!
//! Sources: Phobos `src/Phobos.INI.cpp` (the `[ToolTips]` read:
//! `ExtendedToolTips` default `false`, `MaxWidth` default `0`, and the
//! `CostLabel`/`PowerLabel`/`TimeLabel` CSF keys, default `<none>`) and
//! `src/Misc/PhobosToolTip.cpp` (`HelpText_Techno`, `HelpText_Super` and the
//! `SetMaxWidth` hook at `0x478EF8`). The label defaults are the wide
//! characters Phobos falls back to when no CSF key is given: `$` (U+0024),
//! `⚡` (U+26A1) and `⌚` (U+231A).
//!
//! These settings only take effect while Phobos plays in a game
//! ([`RuleSet::phobos`](crate::rules::ruleset::RuleSet::phobos)); a retail
//! game keeps the retail cameo tip.
//!
//! ## Dependency rules
//! - Part of rules/ — no dependencies on app/, render/, ui/, sim/ or audio/.

use crate::rules::ini_parser::{IniFile, IniSection};

/// Phobos' `$` cost label when `CostLabel` names no CSF entry.
pub const DEFAULT_COST_LABEL: &str = "$";
/// Phobos' `⚡` power label when `PowerLabel` names no CSF entry.
pub const DEFAULT_POWER_LABEL: &str = "\u{26A1}";
/// Phobos' `⌚` time label when `TimeLabel` names no CSF entry.
pub const DEFAULT_TIME_LABEL: &str = "\u{231A}";

/// `uimd.ini [ToolTips]` values. Defaults are the Phobos defaults.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolTipsUi {
    /// `ExtendedToolTips`, default `no`.
    pub extended: bool,
    /// `MaxWidth` in pixels, default `0` (the whole view's width).
    pub max_width: u32,
    /// `CostLabel` CSF key; `None` keeps [`DEFAULT_COST_LABEL`].
    pub cost_label: Option<String>,
    /// `PowerLabel` CSF key; `None` keeps [`DEFAULT_POWER_LABEL`].
    pub power_label: Option<String>,
    /// `TimeLabel` CSF key; `None` keeps [`DEFAULT_TIME_LABEL`].
    pub time_label: Option<String>,
}

impl ToolTipsUi {
    pub fn from_uimd_bytes(bytes: &[u8]) -> Self {
        let Ok(ini) = IniFile::from_bytes(bytes) else {
            log::warn!("Could not parse UIMD.INI for Phobos tooltip settings");
            return Self::default();
        };
        Self::from_ini(&ini)
    }

    pub fn from_ini(ini: &IniFile) -> Self {
        ini.section("ToolTips")
            .map_or_else(Self::default, Self::from_section)
    }

    pub fn from_section(section: &IniSection) -> Self {
        let label = |key: &str| {
            section
                .read_name(key, 0x20)
                .filter(|name| !name.eq_ignore_ascii_case("<none>"))
                .map(str::to_owned)
        };
        Self {
            extended: section.read_bool("ExtendedToolTips", false),
            max_width: u32::try_from(section.read_int("MaxWidth", 0)).unwrap_or(0),
            cost_label: label("CostLabel"),
            power_label: label("PowerLabel"),
            time_label: label("TimeLabel"),
        }
    }
}

/// Phobos `PhobosToolTip::TickTimeToSeconds` without `RealTimeTimers`:
/// frames at the nominal 15 per second.
pub fn frames_to_seconds(frames: i32) -> i32 {
    frames.max(0) / 15
}

/// `mm:ss`, each part zero-padded to two digits as Phobos' `std::setw(2)`
/// with `std::setfill(L'0')` writes them.
pub fn format_minutes_seconds(seconds: i32) -> String {
    let seconds = seconds.max(0);
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// The text of `PhobosToolTip::HelpText_Techno`: the name, then the cost
/// (`+` before a refund), build time and, when nonzero, power on one line,
/// then the description on the lines after it.
#[allow(clippy::too_many_arguments)]
pub fn techno_tip_text(
    name: &str,
    cost: i32,
    build_seconds: i32,
    power: i32,
    description: Option<&str>,
    cost_label: &str,
    time_label: &str,
    power_label: &str,
) -> String {
    let mut text = String::with_capacity(64);
    text.push_str(name);
    text.push('\n');
    if cost < 0 {
        text.push('+');
    }
    text.push_str(cost_label);
    text.push_str(&cost.unsigned_abs().to_string());
    text.push(' ');
    text.push_str(time_label);
    text.push_str(&format_minutes_seconds(build_seconds));
    if power != 0 {
        text.push(' ');
        text.push_str(power_label);
        if power > 0 {
            text.push('+');
        }
        text.push_str(&power.to_string());
    }
    if let Some(description) = description {
        text.push('\n');
        text.push_str(description);
    }
    text
}

/// The text of `PhobosToolTip::HelpText_Super`: the name, then on one line
/// the money (`+` when the weapon pays out) and the recharge time when
/// either is present, then the description.
pub fn super_tip_text(
    name: &str,
    money_amount: i32,
    recharge_seconds: i32,
    description: Option<&str>,
    cost_label: &str,
    time_label: &str,
) -> String {
    let mut text = String::with_capacity(48);
    text.push_str(name);
    let mut wrote_cost = false;
    if money_amount != 0 {
        text.push('\n');
        if money_amount > 0 {
            text.push('+');
        }
        text.push_str(cost_label);
        text.push_str(&money_amount.unsigned_abs().to_string());
        wrote_cost = true;
    }
    if recharge_seconds > 0 {
        text.push(if wrote_cost { ' ' } else { '\n' });
        text.push_str(time_label);
        text.push_str(&format_minutes_seconds(recharge_seconds));
    }
    if let Some(description) = description {
        text.push('\n');
        text.push_str(description);
    }
    text
}

#[cfg(all(test, tests_rules_o_z))]
mod tests {
    use super::*;

    #[test]
    fn absent_section_keeps_retail_tips() {
        let ui = ToolTipsUi::from_uimd_bytes(b"[Sidebar]\nPowerDelta.Show=yes\n");
        assert_eq!(ui, ToolTipsUi::default());
        assert!(!ui.extended);
    }

    #[test]
    fn reloaded_tooltips_section_reads_switch_and_width() {
        let ui = ToolTipsUi::from_uimd_bytes(
            b"[ToolTips]\nExtendedToolTips=yes ; Phobos feature\nMaxWidth=250\nCostLabel=<none>\n",
        );
        assert!(ui.extended);
        assert_eq!(ui.max_width, 250);
        assert_eq!(ui.cost_label, None);
    }

    #[test]
    fn techno_text_matches_phobos_order() {
        assert_eq!(
            techno_tip_text("Bio Reactor", 600, 83, 100, Some("\nUpgradable"), "$", "T", "P"),
            "Bio Reactor\n$600 T01:23 P+100\n\nUpgradable"
        );
        assert_eq!(
            techno_tip_text("Refund", -50, 4, -10, None, "$", "T", "P"),
            "Refund\n+$50 T00:04 P-10"
        );
    }

    #[test]
    fn super_text_writes_cost_and_time_on_one_line() {
        assert_eq!(super_tip_text("Nuke", 0, 600, None, "$", "T"), "Nuke\nT10:00");
        assert_eq!(super_tip_text("Buy", -500, 60, None, "$", "T"), "Buy\n$500 T01:00");
        assert_eq!(super_tip_text("Bare", 0, 0, Some("x"), "$", "T"), "Bare\nx");
    }
}
