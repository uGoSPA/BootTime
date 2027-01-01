use boottime_core::{
    AclState, BackgroundSettings, BootDegradationInfo, BootType, ControlCapability, InstallEdition,
    Locale, SlowdownKind, StartupSourceKind, StartupState, UpdateApplyOutcome, UpdateCheckResult,
};
use boottime_storage::{ConflictPolicy, ImportPlan, ImportReport};

/// Canonical CLI locale type, unified directly with [`boottime_core::Locale`].
pub type Lang = Locale;

/// Localized CLI string catalog backed by [`boottime_core::Locale`].
#[derive(Debug, Clone, Copy)]
pub struct Text {
    locale: Locale,
}

impl Text {
    pub fn new(locale: Locale) -> Self {
        Self { locale }
    }

    pub fn locale(self) -> Locale {
        self.locale
    }

    pub fn lang(self) -> Locale {
        self.locale
    }

    fn pick(self, en: &'static str, zh: &'static str) -> &'static str {
        match self.locale {
            Locale::EnUs => en,
            Locale::ZhCn => zh,
        }
    }

    pub fn no_events(self) -> &'static str {
        self.pick(
            "No boot records found. The current account may lack read access to the log, or the log was cleared.",
            "没有读到开机记录。可能是当前账户没有读取该日志的权限，或日志已被清空。",
        )
    }

    pub fn access_denied_hint(self) -> &'static str {
        self.pick(
            "Hint: Run `boottime setup-acl` once to grant reversible read-only access to the Diagnostics-Performance event log.",
            "提示：请先运行一次 `boottime setup-acl` 授予只读事件日志权限（可随时通过 `boottime setup-acl --restore` 恢复）。",
        )
    }

    pub fn read_failed(self, msg: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Failed to read boot records: {msg}"),
            Locale::ZhCn => format!("读取开机记录失败：{msg}"),
        }
    }

    pub fn last_boot(self, ts: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Current boot started: {ts}"),
            Locale::ZhCn => format!("本次开机时刻：{ts}"),
        }
    }

    pub fn bios_time(self, secs: f64) -> String {
        let unit = self.locale.meta().seconds_unit;
        match self.locale {
            Locale::EnUs => format!("Last BIOS time: {secs:.1}{unit}"),
            Locale::ZhCn => format!("本次 BIOS 用时：{secs:.1}{unit}"),
        }
    }

    pub fn pending(self) -> &'static str {
        self.pick(
            "Note: the record for the current boot has not been written yet (Windows writes it after boot finishes and the system goes idle).",
            "提示：本次开机的记录还没生成（要等开机完成、系统空闲一段时间后才写入）。",
        )
    }

    pub fn too_few(self, count: usize) -> String {
        match self.locale {
            Locale::EnUs => format!("Only {count} record(s) found; the average uses {count}."),
            Locale::ZhCn => format!("只找到 {count} 条记录，平均值按 {count} 次计算。"),
        }
    }

    pub fn avg_label(self, count: usize) -> String {
        match self.locale {
            Locale::EnUs => format!("Average (last {count})"),
            Locale::ZhCn => format!("平均（最近 {count} 次）"),
        }
    }

    pub fn col_start(self) -> &'static str {
        self.pick("Boot start", "开机时刻")
    }
    pub fn col_type(self) -> &'static str {
        self.pick("Type", "类型")
    }
    pub fn col_main(self) -> &'static str {
        self.pick("To desktop (s)", "进桌面前(秒)")
    }
    pub fn col_post(self) -> &'static str {
        self.pick("After desktop (s)", "进桌面后(秒)")
    }
    pub fn col_total(self) -> &'static str {
        self.pick("Total (s)", "总计(秒)")
    }
    pub fn col_apps(self) -> &'static str {
        self.pick("Startup apps", "启动项数")
    }

    pub fn boot_type_badge(self, bt: BootType) -> &'static str {
        match (self.locale, bt) {
            (Locale::EnUs, BootType::Cold) => "Cold",
            (Locale::EnUs, BootType::FastStartup) => "FastStartup",
            (Locale::EnUs, BootType::Hibernate) => "Hibernate",
            (Locale::EnUs, BootType::Unknown) => "Unknown",
            (Locale::ZhCn, BootType::Cold) => "冷启动",
            (Locale::ZhCn, BootType::FastStartup) => "快速启动",
            (Locale::ZhCn, BootType::Hibernate) => "休眠恢复",
            (Locale::ZhCn, BootType::Unknown) => "未知",
        }
    }

    /// Formats a concise explanation of why Windows flagged a boot as degraded.
    pub fn degradation_note(self, deg: Option<&BootDegradationInfo>) -> String {
        let Some(info) = deg else {
            return self
                .pick(
                    "Degraded (Windows rolling baseline; slower than preceding boots, not all-time max)",
                    "偏慢异常（Windows 滚动基线判定，相对前几次开机变慢，并非历史最长）",
                )
                .to_string();
        };

        let kind = match (info.is_step, info.is_gradual, self.locale) {
            (true, true, Locale::EnUs) => Some("step + gradual"),
            (true, true, Locale::ZhCn) => Some("突发+渐进变慢"),
            (true, false, Locale::EnUs) => Some("step increase"),
            (true, false, Locale::ZhCn) => Some("突发变慢"),
            (false, true, Locale::EnUs) => Some("gradual slowdown"),
            (false, true, Locale::ZhCn) => Some("渐进变慢"),
            (false, false, _) => None,
        };
        let delta = info.delta_ms.filter(|&ms| ms > 0).map(|ms| {
            let secs = ms as f64 / 1000.0;
            match self.locale {
                Locale::EnUs => format!("+{secs:.1}s vs Windows baseline"),
                Locale::ZhCn => format!("较基线 +{secs:.1} 秒"),
            }
        });

        let mut parts: Vec<String> = Vec::new();
        if let Some(k) = kind {
            parts.push(k.to_string());
        }
        if let Some(d) = delta {
            parts.push(d);
        }
        if info.root_cause_identified {
            parts.push(
                self.pick("root cause flagged", "系统已识别根因")
                    .to_string(),
            );
        }

        if parts.is_empty() {
            return self.degradation_note(None);
        }
        match self.locale {
            Locale::EnUs => format!("Degraded ({})", parts.join(", ")),
            Locale::ZhCn => format!("偏慢异常（{}）", parts.join("，")),
        }
    }

    pub fn v_header(self, start: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("> {start} boot"),
            Locale::ZhCn => format!("▶ {start} 这次开机"),
        }
    }

    pub fn v_header_at(self, start: &str, desktop: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("> {start} boot (desktop appeared at {desktop})"),
            Locale::ZhCn => format!("▶ {start} 这次开机（桌面出现于 {desktop}）"),
        }
    }

    pub fn pre_title(self) -> &'static str {
        self.pick("[Before the desktop appeared]", "【桌面出现前】")
    }
    pub fn post_title(self) -> &'static str {
        self.pick("[After the desktop appeared]", "【桌面出现后】")
    }
    pub fn unk_title(self) -> &'static str {
        self.pick("[Cannot tell before or after]", "【分不清前后】")
    }
    pub fn run_title(self) -> &'static str {
        self.pick(
            "Commands launched from logon Run registry keys:",
            "登录时 Run 注册表项启动的命令：",
        )
    }
    pub fn run_title_at(self, logon_time: &str) -> String {
        match self.locale {
            Locale::EnUs => {
                format!("Commands launched from logon Run registry keys (the {logon_time} logon):")
            }
            Locale::ZhCn => format!("登录时 Run 注册表项启动的命令（{logon_time} 那次登录）："),
        }
    }
    pub fn slow_title(self) -> &'static str {
        self.pick(
            "System components that slowed startup (drivers, services, policy, etc.; Windows boot performance events):",
            "拖慢开机的系统组件（驱动、服务、组策略等，Windows 开机性能事件）：",
        )
    }
    pub fn slow_app(self) -> &'static str {
        self.pick(
            "Apps that slowed startup (Windows records no start time for them, so it cannot tell whether they ran before or after the desktop appeared):",
            "拖慢开机的应用（Windows 没有记录它们的开始时间，分不清在桌面出现前还是后）：",
        )
    }
    pub fn no_run_pre(self) -> &'static str {
        self.pick(
            "  None. Run-key commands are launched by the desktop shell after the desktop has appeared.",
            "  没有。Run 项命令是桌面程序在桌面出现之后才启动的。",
        )
    }
    pub fn no_run_post(self) -> &'static str {
        self.pick(
            "  None. This logon launched no Run-key commands.",
            "  没有。这次登录没有启动 Run 项命令。",
        )
    }
    pub fn no_run_old(self, oldest: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("  This boot is older than the log retention (log only goes back to {oldest}); its startup commands cannot be confirmed, so none are listed."),
            Locale::ZhCn => format!("  这次开机早于日志保存范围（日志里最早的记录是 {oldest}），无法确认它的启动命令，不列出。"),
        }
    }
    pub fn no_run_log(self) -> &'static str {
        self.pick(
            "  Cannot read the Shell-Core log (no permission, or it is empty); startup commands unavailable.",
            "  读取不到 Shell-Core 日志（没有权限或日志是空的），无法列出启动命令。",
        )
    }
    pub fn no_boot_start(self) -> &'static str {
        self.pick(
            "  This boot record has no boot start time, so it cannot be matched to a logon; none listed.",
            "  这条开机记录里没有开机起始时刻，无法对应到登录记录，不列出。",
        )
    }
    pub fn no_session(self) -> &'static str {
        self.pick(
            "  No logon record for the moment the desktop appeared on this boot was found in the log (it may have been cleared or events were lost); cannot tell whether there were any, so none listed.",
            "  日志里没有找到这次开机桌面出现时的登录记录（日志可能被清空或丢了事件），无法确认有没有，不列出。",
        )
    }
    pub fn late_only(self, time: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("  No logon record for the moment the desktop appeared on this boot; only a later logon at {time} (sign-out/in or user switch), which is not the boot logon, so none listed."),
            Locale::ZhCn => format!("  日志里没有这次开机桌面出现时的登录记录，只有 {time} 一次后来的登录（注销后重新登录或切换用户），那不是开机时的登录，不列出。"),
        }
    }
    pub fn ambiguous(self, count: usize, times: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("  {count} logons around the time the desktop appeared ({times}); cannot tell which one was the boot logon, so none listed."),
            Locale::ZhCn => format!("  桌面出现前后有 {count} 次登录（{times}），分不清哪一次是开机时的登录，不列出。"),
        }
    }
    pub fn other_user(self, time: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("  The boot logon ({time}) was a different account; its startup commands are not listed."),
            Locale::ZhCn => format!("  开机时登录的是另一个账户（{time} 登录），不列出别的账户的启动命令。"),
        }
    }
    pub fn later_logons(self, count: usize) -> String {
        match self.locale {
            Locale::EnUs => format!("  This boot had {count} later logon(s) (sign-out/in or user switch); commands they launched are not counted."),
            Locale::ZhCn => format!("  这次开机后来还有 {count} 次登录（注销后重新登录或切换用户），它们启动的命令不算在内。"),
        }
    }
    pub fn list_separator(self) -> &'static str {
        self.locale.meta().list_separator
    }
    pub fn no_slow(self) -> &'static str {
        self.pick(
            "  No slowdown items were recorded.",
            "  没有记录到拖慢开机的项目。",
        )
    }

    pub fn col_cmd(self) -> &'static str {
        self.pick("Command", "启动命令")
    }
    pub fn col_after(self) -> &'static str {
        self.pick("After desktop (s)", "桌面后(秒)")
    }
    pub fn col_took(self) -> &'static str {
        self.pick("Took (s)", "耗时(秒)")
    }
    pub fn col_kind(self) -> &'static str {
        self.pick("Type", "类型")
    }
    pub fn col_name(self) -> &'static str {
        self.pick("Name", "名称")
    }
    pub fn col_slow_total(self) -> &'static str {
        self.pick("Total (s)", "总耗时(秒)")
    }
    pub fn col_delay(self) -> &'static str {
        self.pick("Delay (s)", "拖慢(秒)")
    }

    pub fn slowdown_kind(self, kind: SlowdownKind) -> &'static str {
        match (self.locale, kind) {
            (Locale::EnUs, SlowdownKind::App) => "App",
            (Locale::EnUs, SlowdownKind::Driver) => "Driver",
            (Locale::EnUs, SlowdownKind::Service) => "Service",
            (Locale::EnUs, SlowdownKind::CoreSystem) => "Core system",
            (Locale::EnUs, SlowdownKind::Prefetch) => "Prefetch",
            (Locale::EnUs, SlowdownKind::BackgroundPrefetch) => "Background prefetch",
            (Locale::EnUs, SlowdownKind::MachinePolicy) => "Machine policy",
            (Locale::EnUs, SlowdownKind::UserPolicy) => "User policy",
            (Locale::EnUs, SlowdownKind::Device) => "Device",
            (Locale::EnUs, SlowdownKind::SessionManager) => "Session manager",
            (Locale::ZhCn, SlowdownKind::App) => "应用",
            (Locale::ZhCn, SlowdownKind::Driver) => "驱动",
            (Locale::ZhCn, SlowdownKind::Service) => "服务",
            (Locale::ZhCn, SlowdownKind::CoreSystem) => "系统核心",
            (Locale::ZhCn, SlowdownKind::Prefetch) => "预读",
            (Locale::ZhCn, SlowdownKind::BackgroundPrefetch) => "后台预读",
            (Locale::ZhCn, SlowdownKind::MachinePolicy) => "计算机策略",
            (Locale::ZhCn, SlowdownKind::UserPolicy) => "用户策略",
            (Locale::ZhCn, SlowdownKind::Device) => "设备",
            (Locale::ZhCn, SlowdownKind::SessionManager) => "会话管理器",
        }
    }

    pub fn footnote(self) -> &'static str {
        self.pick(
            "Note: items are split at the moment the desktop appeared (boot start + time to desktop). Logon Run-key commands are launched by the desktop shell after the desktop appears, so the \"before\" list is usually empty; the \"after\" list only has commands from this boot's logon (current account). Drivers, services, core initialization, prefetching, policy, devices and the session manager belong to the system startup stage before the desktop; apps and background prefetching cannot be placed, so they are listed separately.",
            "说明：以桌面出现的时刻（开机起点 + 进桌面前耗时）为界分成前后两部分。登录时的 Run 项命令由桌面程序在桌面出现之后才启动，所以“桌面出现前”通常没有；“桌面出现后”只列这次开机时那次登录（当前账户）启动的命令。驱动、服务、核心初始化、预读、组策略、设备、会话管理器属于桌面出现前的系统启动阶段；应用和后台预读分不清前后，单独列出。",
        )
    }

    pub fn phase_label(self, phase: &str, fallback: &str) -> String {
        let s = match (self.locale, phase) {
            (Locale::ZhCn, "firmware_ms") => "固件自检 (BIOS/UEFI)",
            (Locale::ZhCn, "hiber_read_ms") => "休眠镜像读取",
            (Locale::ZhCn, "kernel_init_ms") => "内核初始化",
            (Locale::ZhCn, "driver_init_ms") => "驱动加载",
            (Locale::ZhCn, "devices_init_ms") => "设备初始化",
            (Locale::ZhCn, "prefetch_init_ms") => "预读初始化",
            (Locale::ZhCn, "smss_init_ms") => "会话管理器 (SMSS)",
            (Locale::ZhCn, "winlogon_init_ms") => "Winlogon 初始化",
            (Locale::ZhCn, "explorer_init_ms") => "Explorer 初始化",
            (Locale::ZhCn, "shell_startup_ms") => "Shell 启动",
            (Locale::ZhCn, "main_path_ms") => "进桌面前 (MainPath)",
            (Locale::ZhCn, "user_logon_wait_ms") => "等待用户登录",
            (Locale::ZhCn, "post_boot_ms") => "进桌面后 (PostBoot)",
            (Locale::ZhCn, "total_ms") => "系统启动总计",
            _ => fallback,
        };
        s.to_string()
    }

    pub fn source_kind(self, kind: StartupSourceKind) -> &'static str {
        match (self.locale, kind) {
            (Locale::EnUs, StartupSourceKind::RegistryRun) => "Run",
            (Locale::EnUs, StartupSourceKind::RegistryRunOnce) => "RunOnce",
            (Locale::EnUs, StartupSourceKind::RegistryPolicyRun) => "PolicyRun",
            (Locale::EnUs, StartupSourceKind::StartupFolder) => "StartupFolder",
            (Locale::EnUs, StartupSourceKind::MsixStartupTask) => "MSIX",
            (Locale::EnUs, StartupSourceKind::ScheduledTask) => "Task",
            (Locale::EnUs, StartupSourceKind::WindowsService) => "Service",
            (Locale::EnUs, StartupSourceKind::AdvancedAutorun) => "Advanced",
            (Locale::ZhCn, StartupSourceKind::RegistryRun) => "Run 注册表",
            (Locale::ZhCn, StartupSourceKind::RegistryRunOnce) => "RunOnce",
            (Locale::ZhCn, StartupSourceKind::RegistryPolicyRun) => "策略 Run",
            (Locale::ZhCn, StartupSourceKind::StartupFolder) => "启动文件夹",
            (Locale::ZhCn, StartupSourceKind::MsixStartupTask) => "MSIX 任务",
            (Locale::ZhCn, StartupSourceKind::ScheduledTask) => "计划任务",
            (Locale::ZhCn, StartupSourceKind::WindowsService) => "服务",
            (Locale::ZhCn, StartupSourceKind::AdvancedAutorun) => "高级自启",
        }
    }

    pub fn startup_state(self, state: StartupState) -> &'static str {
        match (self.locale, state) {
            (Locale::EnUs, StartupState::Enabled) => "Enabled",
            (Locale::EnUs, StartupState::Disabled) => "Disabled",
            (Locale::EnUs, StartupState::Unknown) => "Unknown",
            (Locale::ZhCn, StartupState::Enabled) => "已启用",
            (Locale::ZhCn, StartupState::Disabled) => "已禁用",
            (Locale::ZhCn, StartupState::Unknown) => "未知",
        }
    }

    pub fn capability(self, cap: ControlCapability) -> &'static str {
        match (self.locale, cap) {
            (Locale::EnUs, ControlCapability::Toggleable) => "Toggleable",
            (Locale::EnUs, ControlCapability::ElevationRequired) => "UAC",
            (Locale::EnUs, ControlCapability::ReadOnly) => "ReadOnly",
            (Locale::EnUs, ControlCapability::SystemProtected) => "Protected",
            (Locale::EnUs, ControlCapability::PolicyManaged) => "Policy",
            (Locale::ZhCn, ControlCapability::Toggleable) => "可切换",
            (Locale::ZhCn, ControlCapability::ElevationRequired) => "需提权",
            (Locale::ZhCn, ControlCapability::ReadOnly) => "只读",
            (Locale::ZhCn, ControlCapability::SystemProtected) => "系统保护",
            (Locale::ZhCn, ControlCapability::PolicyManaged) => "策略托管",
        }
    }

    pub fn acl_state(self, state: AclState) -> &'static str {
        match (self.locale, state) {
            (Locale::EnUs, AclState::Granted) => "Granted",
            (Locale::EnUs, AclState::NotGranted) => "Not granted",
            (Locale::EnUs, AclState::Unknown) => "Unknown",
            (Locale::ZhCn, AclState::Granted) => "已授权",
            (Locale::ZhCn, AclState::NotGranted) => "未授权",
            (Locale::ZhCn, AclState::Unknown) => "未知",
        }
    }

    pub fn no_startup_items(self) -> &'static str {
        self.pick("No matching startup items found.", "没有找到匹配的启动项。")
    }

    pub fn no_history(self) -> &'static str {
        self.pick(
            "No change baselines recorded yet.",
            "还没有记录任何变更基线。",
        )
    }

    pub fn test_notify_sent(self, title: &str) -> String {
        match self.locale {
            Locale::EnUs => format!("Sent test boot briefing notification: {title}"),
            Locale::ZhCn => format!("已发送测试开机简报通知：{title}"),
        }
    }

    pub fn format_background_settings(self, settings: &BackgroundSettings) -> String {
        match self.locale {
            Locale::ZhCn => format!(
                "开机后台检查：{:?} ({})\n开机时长简报通知：{}（实际生效：{}）\n休眠恢复通知：{}（计划任务：{:?}，实际生效：{}）\n休眠恢复任务命令：{}\nWindows 应用身份注册：{}\nWindows 系统通知开关：{:?}\n启动命令：{}\n最近运行：{:?}",
                settings.startup_registration,
                if settings.startup_task_enabled { "已开启" } else { "已关闭" },
                if settings.post_boot_notify_enabled { "已开启" } else { "已关闭" },
                if settings.effective_post_boot_notify { "是" } else { "否" },
                if settings.hibernate_notify_enabled { "已开启" } else { "已关闭" },
                settings.hibernate_task_registration,
                if settings.effective_hibernate_notify { "是" } else { "否" },
                settings.hibernate_task_command.as_deref().unwrap_or("-"),
                if settings.windows_app_identity_registered { "已注册" } else { "未注册" },
                settings.windows_notifications_enabled,
                settings.startup_command.as_deref().unwrap_or("-"),
                settings.last_post_boot_run_utc,
            ),
            Locale::EnUs => format!(
                "Startup check: {:?} ({})\nPost-boot briefing notification: {} (effective: {})\nHibernate resume notification: {} (scheduled task: {:?}, effective: {})\nHibernate task command: {}\nWindows app identity registered: {}\nWindows notification setting: {:?}\nStartup command: {}\nLast run: {:?}",
                settings.startup_registration,
                if settings.startup_task_enabled { "enabled" } else { "disabled" },
                if settings.post_boot_notify_enabled { "enabled" } else { "disabled" },
                if settings.effective_post_boot_notify { "yes" } else { "no" },
                if settings.hibernate_notify_enabled { "enabled" } else { "disabled" },
                settings.hibernate_task_registration,
                if settings.effective_hibernate_notify { "yes" } else { "no" },
                settings.hibernate_task_command.as_deref().unwrap_or("-"),
                if settings.windows_app_identity_registered { "yes" } else { "no" },
                settings.windows_notifications_enabled,
                settings.startup_command.as_deref().unwrap_or("-"),
                settings.last_post_boot_run_utc,
            ),
        }
    }

    pub fn format_update_check_summary(
        self,
        check: &UpdateCheckResult,
        latest_version: &str,
        needs_apply: bool,
        localized_notes: &str,
    ) -> String {
        let current_version = &check.current_version;
        let edition_label = check.edition.display_label(self.locale);
        let arch = check.arch.as_str();
        let asset_name = check.asset_name.as_deref().unwrap_or("");
        let mut out = match self.locale {
            Locale::ZhCn => format!(
                "当前版本：v{current_version}\n安装类型：{edition_label}\n架构：{arch}\n最新版本：v{latest_version}\n匹配产物：{asset_name}\n",
            ),
            Locale::EnUs => format!(
                "Current version: v{current_version}\nEdition: {edition_label}\nArchitecture: {arch}\nLatest version: v{latest_version}\nTarget artifact: {asset_name}\n",
            ),
        };
        if needs_apply {
            match self.locale {
                Locale::ZhCn => {
                    out.push_str(&format!(
                        "\n发现新版本：v{current_version} -> v{latest_version}\n"
                    ));
                    if !localized_notes.is_empty() {
                        out.push_str(&format!("\n更新内容：\n{localized_notes}\n"));
                    }
                    out.push_str("\n运行 `boottime update` 即可校验并更新。\n");
                }
                Locale::EnUs => {
                    out.push_str(&format!(
                        "\nUpdate available: v{current_version} -> v{latest_version}\n"
                    ));
                    if !localized_notes.is_empty() {
                        out.push_str(&format!("\nWhat's New:\n{localized_notes}\n"));
                    }
                    out.push_str(
                        "\nRun `boottime update` to download, verify SHA-256, and update.\n",
                    );
                }
            }
        } else {
            out.push_str(self.pick("\nYou are already up to date.\n", "\n当前已是最新版本。\n"));
        }
        out
    }

    pub fn format_update_confirm_prompt(
        self,
        current_version: &str,
        edition: InstallEdition,
        latest_version: &str,
        asset_name: &str,
        localized_notes: &str,
    ) -> String {
        let edition_label = edition.display_label(self.locale);
        let mut out = match self.locale {
            Locale::ZhCn => format!(
                "准备更新 BootTime：v{current_version} -> v{latest_version}（{edition_label}）\n产物：{asset_name}\n"
            ),
            Locale::EnUs => format!(
                "Update BootTime: v{current_version} -> v{latest_version} ({edition_label})\nArtifact: {asset_name}\n"
            ),
        };
        if !localized_notes.is_empty() {
            let heading = self.pick("What's New:", "更新内容：");
            out.push_str(&format!("\n{heading}\n{localized_notes}\n"));
        }
        out.push_str(self.pick(
            "\nDownload, verify SHA-256, and apply update now? [y/N] ",
            "\n继续下载、校验 SHA-256 并更新吗？[y/N] ",
        ));
        out
    }

    pub fn update_cancelled(self) -> &'static str {
        self.pick(
            "Update cancelled (pass `--yes` in non-interactive shells).",
            "已取消更新（非交互环境请附加 `--yes`）。",
        )
    }

    pub fn format_update_applied(
        self,
        edition: InstallEdition,
        outcome: &UpdateApplyOutcome,
    ) -> String {
        match self.locale {
            Locale::ZhCn => format!(
                "已校验 SHA-256（{}）并启动更新：\n{}\n{}",
                outcome.sha256,
                outcome.asset_name,
                if matches!(edition, InstallEdition::FullInstalled) {
                    "已启动一键原位更新（无向导、自动关闭），待进度窗口关闭后运行 `boottime --version` 即可验证。"
                } else {
                    "已启动后台替换脚本，本进程退出后将自动完成文件更新。"
                }
            ),
            Locale::EnUs => format!(
                "SHA-256 verified ({}).\n{}",
                outcome.sha256, outcome.message
            ),
        }
    }

    pub fn format_import_plan(self, plan: &ImportPlan) -> String {
        match self.locale {
            Locale::ZhCn => format!(
                "历史存档预览（格式 v{}）\n  开机记录：新增 {}，冲突 {}，相同 {}\n  变更基线：新增 {}，冲突 {}，相同 {}\n  启动项快照：新增 {}，冲突 {}，相同 {}\n",
                plan.archive_format_version,
                plan.new_boots,
                plan.conflicting_boot_ids.len(),
                plan.identical_boots,
                plan.new_baselines,
                plan.conflicting_baseline_ids.len(),
                plan.identical_baselines,
                plan.new_snapshots,
                plan.conflicting_snapshots.len(),
                plan.identical_snapshots,
            ),
            Locale::EnUs => format!(
                "History Archive Import Preview (format v{})\n  Boot Records:      {} new, {} conflicts, {} identical\n  Change Baselines:  {} new, {} conflicts, {} identical\n  Startup Snapshots: {} new, {} conflicts, {} identical\n",
                plan.archive_format_version,
                plan.new_boots,
                plan.conflicting_boot_ids.len(),
                plan.identical_boots,
                plan.new_baselines,
                plan.conflicting_baseline_ids.len(),
                plan.identical_baselines,
                plan.new_snapshots,
                plan.conflicting_snapshots.len(),
                plan.identical_snapshots,
            ),
        }
    }

    pub fn format_import_conflict_required(self, plan: &ImportPlan) -> String {
        match self.locale {
            Locale::ZhCn => format!(
                "检测到 {} 处本地历史冲突（开机记录 {}、变更基线 {}、启动项快照 {}）。请指定 `--on-conflict keep`（保留本地）或 `--on-conflict overwrite`（导入覆盖本地），或附加 `--dry-run` 仅预览。",
                plan.total_conflicts(),
                plan.conflicting_boot_ids.len(),
                plan.conflicting_baseline_ids.len(),
                plan.conflicting_snapshots.len(),
            ),
            Locale::EnUs => format!(
                "Found {} conflict(s) with local history ({} boot(s), {} baseline(s), {} snapshot(s)). Re-run with `--on-conflict keep` or `--on-conflict overwrite`, or pass `--dry-run` to inspect.",
                plan.total_conflicts(),
                plan.conflicting_boot_ids.len(),
                plan.conflicting_baseline_ids.len(),
                plan.conflicting_snapshots.len(),
            ),
        }
    }

    pub fn format_import_report(self, report: &ImportReport) -> String {
        let policy_label = match (self.locale, report.policy) {
            (Locale::ZhCn, ConflictPolicy::KeepLocal) => "保留本地",
            (Locale::ZhCn, ConflictPolicy::OverwriteWithImported) => "导入覆盖本地",
            (Locale::EnUs, ConflictPolicy::KeepLocal) => "keep local",
            (Locale::EnUs, ConflictPolicy::OverwriteWithImported) => "overwrite local",
        };
        match self.locale {
            Locale::ZhCn => format!(
                "历史数据导入完成（冲突策略：{}）\n  开机记录：新增 {}，覆盖 {}，跳过 {}\n  变更基线：新增 {}，覆盖 {}，跳过 {}\n  启动项快照：新增 {}，覆盖 {}，跳过 {}\n",
                policy_label,
                report.boots_inserted,
                report.boots_overwritten,
                report.boots_skipped,
                report.baselines_inserted,
                report.baselines_overwritten,
                report.baselines_skipped,
                report.snapshots_inserted,
                report.snapshots_overwritten,
                report.snapshots_skipped,
            ),
            Locale::EnUs => format!(
                "History Archive imported (conflict policy: {})\n  Boot Records:      {} inserted, {} overwritten, {} skipped\n  Change Baselines:  {} inserted, {} overwritten, {} skipped\n  Startup Snapshots: {} inserted, {} overwritten, {} skipped\n",
                policy_label,
                report.boots_inserted,
                report.boots_overwritten,
                report.boots_skipped,
                report.baselines_inserted,
                report.baselines_overwritten,
                report.baselines_skipped,
                report.snapshots_inserted,
                report.snapshots_overwritten,
                report.snapshots_skipped,
            ),
        }
    }
}
