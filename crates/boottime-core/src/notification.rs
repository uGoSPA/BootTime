//! Post-boot notification payload builder, Windows Toast XML formatter, and deep-link URI parser.

use crate::model::{
    BootNotificationPayload, BootRecord, BootType, LaunchTarget, SlowdownItem, BOOTTIME_URI_SCHEME,
};

fn format_seconds(ms: u64, lang_is_zh: bool) -> String {
    let secs = ms as f64 / 1000.0;
    if lang_is_zh {
        format!("{secs:.1} 秒")
    } else {
        format!("{secs:.1} s")
    }
}

fn boot_type_label(boot_type: BootType, lang_is_zh: bool) -> &'static str {
    match (boot_type, lang_is_zh) {
        (BootType::Cold, true) => "冷启动",
        (BootType::Cold, false) => "Cold boot",
        (BootType::FastStartup, true) => "快速启动",
        (BootType::FastStartup, false) => "Fast startup",
        (BootType::Hibernate, true) => "休眠恢复",
        (BootType::Hibernate, false) => "Hibernate resume",
        (BootType::Unknown, true) => "启动类型未知",
        (BootType::Unknown, false) => "Unknown boot type",
    }
}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// Builds a concise, bilingual post-boot briefing notification payload from a finalized boot record.
pub fn build_boot_notification_payload(
    boot: &BootRecord,
    previous_same_type: Option<&BootRecord>,
    top_slowdown: Option<&SlowdownItem>,
    lang_is_zh: bool,
) -> BootNotificationPayload {
    let total = format_seconds(boot.phases.total_ms, lang_is_zh);
    let main = format_seconds(boot.phases.main_path_ms, lang_is_zh);
    let post = format_seconds(boot.phases.post_boot_ms, lang_is_zh);
    let bt_label = boot_type_label(boot.boot_type, lang_is_zh);
    let firmware_ms = boot.firmware_ms.or(boot.phases.firmware_ms);

    let title = match (boot.boot_type, lang_is_zh) {
        (BootType::FastStartup, true) => format!("快速启动完成 · {total}"),
        (BootType::FastStartup, false) => format!("Fast startup complete · {total}"),
        (BootType::Hibernate, true) => format!("休眠恢复完成 · {total}"),
        (BootType::Hibernate, false) => format!("Hibernate resume complete · {total}"),
        (_, true) => format!("开机完成 · {total}"),
        (_, false) => format!("Boot complete · {total}"),
    };

    let summary_line = if let Some(hiber_ms) = boot.phases.hiber_read_ms {
        if boot.phases.post_boot_ms == 0 {
            let hiber_s = format_seconds(hiber_ms, lang_is_zh);
            let wake_ms = boot.phases.main_path_ms.saturating_sub(hiber_ms);
            let wake_s = format_seconds(wake_ms, lang_is_zh);
            match (firmware_ms, lang_is_zh) {
                (Some(fw), true) => {
                    let fw_s = format_seconds(fw, true);
                    format!("{bt_label} · 固件 {fw_s} + 休眠读取 {hiber_s} + 系统恢复 {wake_s}")
                }
                (Some(fw), false) => {
                    let fw_s = format_seconds(fw, false);
                    format!("{bt_label} · Firmware {fw_s} + Hiber read {hiber_s} + Resume {wake_s}")
                }
                (None, true) => {
                    format!("{bt_label} · 休眠读取 {hiber_s} + 系统恢复 {wake_s}")
                }
                (None, false) => {
                    format!("{bt_label} · Hiber read {hiber_s} + Resume {wake_s}")
                }
            }
        } else {
            match (firmware_ms, lang_is_zh) {
                (Some(fw), true) => {
                    let fw_s = format_seconds(fw, true);
                    format!("{bt_label} · 固件 {fw_s} + 主路径 {main} + 桌面上线 {post}")
                }
                (Some(fw), false) => {
                    let fw_s = format_seconds(fw, false);
                    format!("{bt_label} · Firmware {fw_s} + Main path {main} + Post-boot {post}")
                }
                (None, true) => format!("{bt_label} · 主路径 {main} + 桌面上线 {post}"),
                (None, false) => format!("{bt_label} · Main path {main} + Post-boot {post}"),
            }
        }
    } else {
        match (firmware_ms, lang_is_zh) {
            (Some(fw), true) => {
                let fw_s = format_seconds(fw, true);
                format!("{bt_label} · 固件 {fw_s} + 主路径 {main} + 桌面上线 {post}")
            }
            (Some(fw), false) => {
                let fw_s = format_seconds(fw, false);
                format!("{bt_label} · Firmware {fw_s} + Main path {main} + Post-boot {post}")
            }
            (None, true) => format!("{bt_label} · 主路径 {main} + 桌面上线 {post}"),
            (None, false) => format!("{bt_label} · Main path {main} + Post-boot {post}"),
        }
    };

    let delta_part = previous_same_type.map(|prev| {
        let diff_ms = boot.phases.total_ms as i64 - prev.phases.total_ms as i64;
        let abs_s = format_seconds(diff_ms.unsigned_abs(), lang_is_zh);
        let prev_s = format_seconds(prev.phases.total_ms, lang_is_zh);
        if diff_ms < 0 {
            if lang_is_zh {
                format!("比上次{bt_label}快 {abs_s}（上次 {prev_s}）")
            } else {
                format!("-{abs_s} faster than previous {bt_label} ({prev_s})")
            }
        } else if diff_ms > 0 {
            if lang_is_zh {
                format!("比上次{bt_label}慢 {abs_s}（上次 {prev_s}）")
            } else {
                format!("+{abs_s} slower than previous {bt_label} ({prev_s})")
            }
        } else if lang_is_zh {
            format!("与上次{bt_label}耗时相同（{prev_s}）")
        } else {
            format!("Same duration as previous {bt_label} ({prev_s})")
        }
    });

    let slowdown_part = top_slowdown.filter(|s| s.degradation_ms > 0).map(|s| {
        let deg_s = format_seconds(s.degradation_ms, lang_is_zh);
        if lang_is_zh {
            format!("主要拖慢项：{}（+{deg_s}）", s.display_name)
        } else {
            format!("Top delay: {} (+{deg_s})", s.display_name)
        }
    });

    let detail_line = match (delta_part, slowdown_part) {
        (Some(d), Some(s)) => Some(format!("{d} · {s}")),
        (Some(d), None) => Some(d),
        (None, Some(s)) => Some(s),
        (None, None) => None,
    };

    let action_label = if lang_is_zh {
        "查看阶段瀑布图".to_string()
    } else {
        "View Waterfall".to_string()
    };

    BootNotificationPayload {
        boot_id: boot.boot_id.clone(),
        title,
        summary_line,
        detail_line,
        launch_uri: format!("{BOOTTIME_URI_SCHEME}://boot/{}", boot.boot_id),
        action_label,
        attribution: "BootTime".to_string(),
    }
}

/// Renders a valid Windows `ToastGeneric` XML document for WinRT `ToastNotificationManager`.
pub fn format_toast_xml(payload: &BootNotificationPayload) -> String {
    let launch = escape_xml(&payload.launch_uri);
    let title = escape_xml(&payload.title);
    let summary = escape_xml(&payload.summary_line);
    let attribution = escape_xml(&payload.attribution);
    let action_label = escape_xml(&payload.action_label);

    let detail_tag = payload
        .detail_line
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|d| format!("<text>{}</text>", escape_xml(d)))
        .unwrap_or_default();

    format!(
        r#"<toast activationType="protocol" launch="{launch}"><visual><binding template="ToastGeneric"><text>{title}</text><text>{summary}</text>{detail_tag}<text placement="attribution">{attribution}</text></binding></visual><actions><action content="{action_label}" activationType="protocol" arguments="{launch}" /></actions><audio src="ms-winsoundevent:Notification.Default" /></toast>"#
    )
}

fn is_safe_boot_id(boot_id: &str) -> bool {
    !boot_id.is_empty()
        && boot_id.len() <= 128
        && boot_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

/// Parses a `boottime://` activation URI into a safe navigation target.
///
/// Supported routes:
/// - `boottime://boot/<boot_id>`
/// - `boottime://settings`
/// - `boottime://overview`
pub fn parse_boottime_launch_uri(uri: &str) -> Option<LaunchTarget> {
    let trimmed = uri.trim();
    let prefix = format!("{BOOTTIME_URI_SCHEME}://");
    if trimmed.len() < prefix.len() {
        return None;
    }
    let (head, rest) = trimmed.split_at(prefix.len());
    if !head.eq_ignore_ascii_case(&prefix) {
        return None;
    }

    let path = rest.trim_matches('/');
    if path.is_empty() {
        return None;
    }

    if path.eq_ignore_ascii_case("overview") {
        return Some(LaunchTarget {
            page: "overview".to_string(),
            boot_id: None,
        });
    }
    if path.eq_ignore_ascii_case("settings") {
        return Some(LaunchTarget {
            page: "settings".to_string(),
            boot_id: None,
        });
    }
    if let Some((route, id)) = path.split_once('/') {
        if route.eq_ignore_ascii_case("boot") && is_safe_boot_id(id) {
            return Some(LaunchTarget {
                page: "waterfall".to_string(),
                boot_id: Some(id.to_string()),
            });
        }
    }

    None
}
