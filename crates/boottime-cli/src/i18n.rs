use boottime_core::{
    AclState, BootDegradationInfo, BootType, ControlCapability, SlowdownKind, StartupSourceKind,
    StartupState,
};

/// Supported UI languages for CLI text output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    /// Detects language from `LC_ALL`, `LC_MESSAGES`, or `LANG`, defaulting to English.
    pub fn detect() -> Self {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let trimmed = val.trim().to_ascii_lowercase();
                if !trimmed.is_empty() && trimmed != "c" && trimmed != "posix" {
                    return if trimmed.starts_with("zh") {
                        Self::Zh
                    } else {
                        Self::En
                    };
                }
            }
        }
        Self::En
    }

    /// Parses an explicit `--lang` argument value.
    pub fn parse_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en_us" => Some(Self::En),
            "zh" | "zh-cn" | "zh_cn" | "zh-hans" => Some(Self::Zh),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en-US",
            Self::Zh => "zh-CN",
        }
    }
}

/// Lightweight bilingual string table preserving BootTime's en-US and zh-CN phrasing.
#[derive(Debug, Clone, Copy)]
pub struct Text {
    lang: Lang,
}

impl Text {
    pub fn new(lang: Lang) -> Self {
        Self { lang }
    }

    pub fn lang(self) -> Lang {
        self.lang
    }

    fn pick(self, en: &'static str, zh: &'static str) -> &'static str {
        match self.lang {
            Lang::En => en,
            Lang::Zh => zh,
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
        match self.lang {
            Lang::En => format!("Failed to read boot records: {msg}"),
            Lang::Zh => format!("读取开机记录失败：{msg}"),
        }
    }

    pub fn last_boot(self, ts: &str) -> String {
        match self.lang {
            Lang::En => format!("Current boot started: {ts}"),
            Lang::Zh => format!("本次开机时刻：{ts}"),
        }
    }

    pub fn bios_time(self, secs: f64) -> String {
        match self.lang {
            Lang::En => format!("Last BIOS time: {secs:.1} s"),
            Lang::Zh => format!("本次 BIOS 用时：{secs:.1} 秒"),
        }
    }

    pub fn pending(self) -> &'static str {
        self.pick(
            "Note: the record for the current boot has not been written yet (Windows writes it after boot finishes and the system goes idle).",
            "提示：本次开机的记录还没生成（要等开机完成、系统空闲一段时间后才写入）。",
        )
    }

    pub fn too_few(self, count: usize) -> String {
        match self.lang {
            Lang::En => format!("Only {count} record(s) found; the average uses {count}."),
            Lang::Zh => format!("只找到 {count} 条记录，平均值按 {count} 次计算。"),
        }
    }

    pub fn avg_label(self, count: usize) -> String {
        match self.lang {
            Lang::En => format!("Average (last {count})"),
            Lang::Zh => format!("平均（最近 {count} 次）"),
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
        match (self.lang, bt) {
            (Lang::En, BootType::Cold) => "Cold",
            (Lang::En, BootType::FastStartup) => "FastStartup",
            (Lang::En, BootType::Hibernate) => "Hibernate",
            (Lang::En, BootType::Unknown) => "Unknown",
            (Lang::Zh, BootType::Cold) => "冷启动",
            (Lang::Zh, BootType::FastStartup) => "快速启动",
            (Lang::Zh, BootType::Hibernate) => "休眠恢复",
            (Lang::Zh, BootType::Unknown) => "未知",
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

        let kind = match (info.is_step, info.is_gradual, self.lang) {
            (true, true, Lang::En) => Some("step + gradual"),
            (true, true, Lang::Zh) => Some("突发+渐进变慢"),
            (true, false, Lang::En) => Some("step increase"),
            (true, false, Lang::Zh) => Some("突发变慢"),
            (false, true, Lang::En) => Some("gradual slowdown"),
            (false, true, Lang::Zh) => Some("渐进变慢"),
            (false, false, _) => None,
        };
        let delta = info.delta_ms.filter(|&ms| ms > 0).map(|ms| {
            let secs = ms as f64 / 1000.0;
            match self.lang {
                Lang::En => format!("+{secs:.1}s vs Windows baseline"),
                Lang::Zh => format!("较基线 +{secs:.1} 秒"),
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
        match self.lang {
            Lang::En => format!("Degraded ({})", parts.join(", ")),
            Lang::Zh => format!("偏慢异常（{}）", parts.join("，")),
        }
    }

    pub fn v_header(self, start: &str) -> String {
        match self.lang {
            Lang::En => format!("> {start} boot"),
            Lang::Zh => format!("▶ {start} 这次开机"),
        }
    }

    pub fn v_header_at(self, start: &str, desktop: &str) -> String {
        match self.lang {
            Lang::En => format!("> {start} boot (desktop appeared at {desktop})"),
            Lang::Zh => format!("▶ {start} 这次开机（桌面出现于 {desktop}）"),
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
        match self.lang {
            Lang::En => {
                format!("Commands launched from logon Run registry keys (the {logon_time} logon):")
            }
            Lang::Zh => format!("登录时 Run 注册表项启动的命令（{logon_time} 那次登录）："),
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
        match self.lang {
            Lang::En => format!("  This boot is older than the log retention (log only goes back to {oldest}); its startup commands cannot be confirmed, so none are listed."),
            Lang::Zh => format!("  这次开机早于日志保存范围（日志里最早的记录是 {oldest}），无法确认它的启动命令，不列出。"),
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
        match self.lang {
            Lang::En => format!("  No logon record for the moment the desktop appeared on this boot; only a later logon at {time} (sign-out/in or user switch), which is not the boot logon, so none listed."),
            Lang::Zh => format!("  日志里没有这次开机桌面出现时的登录记录，只有 {time} 一次后来的登录（注销后重新登录或切换用户），那不是开机时的登录，不列出。"),
        }
    }
    pub fn ambiguous(self, count: usize, times: &str) -> String {
        match self.lang {
            Lang::En => format!("  {count} logons around the time the desktop appeared ({times}); cannot tell which one was the boot logon, so none listed."),
            Lang::Zh => format!("  桌面出现前后有 {count} 次登录（{times}），分不清哪一次是开机时的登录，不列出。"),
        }
    }
    pub fn other_user(self, time: &str) -> String {
        match self.lang {
            Lang::En => format!("  The boot logon ({time}) was a different account; its startup commands are not listed."),
            Lang::Zh => format!("  开机时登录的是另一个账户（{time} 登录），不列出别的账户的启动命令。"),
        }
    }
    pub fn later_logons(self, count: usize) -> String {
        match self.lang {
            Lang::En => format!("  This boot had {count} later logon(s) (sign-out/in or user switch); commands they launched are not counted."),
            Lang::Zh => format!("  这次开机后来还有 {count} 次登录（注销后重新登录或切换用户），它们启动的命令不算在内。"),
        }
    }
    pub fn list_separator(self) -> &'static str {
        self.pick(", ", "、")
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
        match (self.lang, kind) {
            (Lang::En, SlowdownKind::App) => "App",
            (Lang::En, SlowdownKind::Driver) => "Driver",
            (Lang::En, SlowdownKind::Service) => "Service",
            (Lang::En, SlowdownKind::CoreSystem) => "Core system",
            (Lang::En, SlowdownKind::Prefetch) => "Prefetch",
            (Lang::En, SlowdownKind::BackgroundPrefetch) => "Background prefetch",
            (Lang::En, SlowdownKind::MachinePolicy) => "Machine policy",
            (Lang::En, SlowdownKind::UserPolicy) => "User policy",
            (Lang::En, SlowdownKind::Device) => "Device",
            (Lang::En, SlowdownKind::SessionManager) => "Session manager",
            (Lang::Zh, SlowdownKind::App) => "应用",
            (Lang::Zh, SlowdownKind::Driver) => "驱动",
            (Lang::Zh, SlowdownKind::Service) => "服务",
            (Lang::Zh, SlowdownKind::CoreSystem) => "系统核心",
            (Lang::Zh, SlowdownKind::Prefetch) => "预读",
            (Lang::Zh, SlowdownKind::BackgroundPrefetch) => "后台预读",
            (Lang::Zh, SlowdownKind::MachinePolicy) => "计算机策略",
            (Lang::Zh, SlowdownKind::UserPolicy) => "用户策略",
            (Lang::Zh, SlowdownKind::Device) => "设备",
            (Lang::Zh, SlowdownKind::SessionManager) => "会话管理器",
        }
    }

    pub fn footnote(self) -> &'static str {
        self.pick(
            "Note: items are split at the moment the desktop appeared (boot start + time to desktop). Logon Run-key commands are launched by the desktop shell after the desktop appears, so the \"before\" list is usually empty; the \"after\" list only has commands from this boot's logon (current account). Drivers, services, core initialization, prefetching, policy, devices and the session manager belong to the system startup stage before the desktop; apps and background prefetching cannot be placed, so they are listed separately.",
            "说明：以桌面出现的时刻（开机起点 + 进桌面前耗时）为界分成前后两部分。登录时的 Run 项命令由桌面程序在桌面出现之后才启动，所以“桌面出现前”通常没有；“桌面出现后”只列这次开机时那次登录（当前账户）启动的命令。驱动、服务、核心初始化、预读、组策略、设备、会话管理器属于桌面出现前的系统启动阶段；应用和后台预读分不清前后，单独列出。",
        )
    }

    pub fn phase_label(self, phase: &str, fallback: &str) -> String {
        let s = match (self.lang, phase) {
            (Lang::Zh, "firmware_ms") => "固件自检 (BIOS/UEFI)",
            (Lang::Zh, "hiber_read_ms") => "休眠镜像读取",
            (Lang::Zh, "kernel_init_ms") => "内核初始化",
            (Lang::Zh, "driver_init_ms") => "驱动加载",
            (Lang::Zh, "devices_init_ms") => "设备初始化",
            (Lang::Zh, "prefetch_init_ms") => "预读初始化",
            (Lang::Zh, "smss_init_ms") => "会话管理器 (SMSS)",
            (Lang::Zh, "winlogon_init_ms") => "Winlogon 初始化",
            (Lang::Zh, "explorer_init_ms") => "Explorer 初始化",
            (Lang::Zh, "shell_startup_ms") => "Shell 启动",
            (Lang::Zh, "main_path_ms") => "进桌面前 (MainPath)",
            (Lang::Zh, "user_logon_wait_ms") => "等待用户登录",
            (Lang::Zh, "post_boot_ms") => "进桌面后 (PostBoot)",
            (Lang::Zh, "total_ms") => "系统启动总计",
            _ => fallback,
        };
        s.to_string()
    }

    pub fn source_kind(self, kind: StartupSourceKind) -> &'static str {
        match (self.lang, kind) {
            (Lang::En, StartupSourceKind::RegistryRun) => "Run",
            (Lang::En, StartupSourceKind::RegistryRunOnce) => "RunOnce",
            (Lang::En, StartupSourceKind::RegistryPolicyRun) => "PolicyRun",
            (Lang::En, StartupSourceKind::StartupFolder) => "StartupFolder",
            (Lang::En, StartupSourceKind::MsixStartupTask) => "MSIX",
            (Lang::En, StartupSourceKind::ScheduledTask) => "Task",
            (Lang::En, StartupSourceKind::WindowsService) => "Service",
            (Lang::En, StartupSourceKind::AdvancedAutorun) => "Advanced",
            (Lang::Zh, StartupSourceKind::RegistryRun) => "Run 注册表",
            (Lang::Zh, StartupSourceKind::RegistryRunOnce) => "RunOnce",
            (Lang::Zh, StartupSourceKind::RegistryPolicyRun) => "策略 Run",
            (Lang::Zh, StartupSourceKind::StartupFolder) => "启动文件夹",
            (Lang::Zh, StartupSourceKind::MsixStartupTask) => "MSIX 任务",
            (Lang::Zh, StartupSourceKind::ScheduledTask) => "计划任务",
            (Lang::Zh, StartupSourceKind::WindowsService) => "服务",
            (Lang::Zh, StartupSourceKind::AdvancedAutorun) => "高级自启",
        }
    }

    pub fn startup_state(self, state: StartupState) -> &'static str {
        match (self.lang, state) {
            (Lang::En, StartupState::Enabled) => "Enabled",
            (Lang::En, StartupState::Disabled) => "Disabled",
            (Lang::En, StartupState::Unknown) => "Unknown",
            (Lang::Zh, StartupState::Enabled) => "已启用",
            (Lang::Zh, StartupState::Disabled) => "已禁用",
            (Lang::Zh, StartupState::Unknown) => "未知",
        }
    }

    pub fn capability(self, cap: ControlCapability) -> &'static str {
        match (self.lang, cap) {
            (Lang::En, ControlCapability::Toggleable) => "Toggleable",
            (Lang::En, ControlCapability::ElevationRequired) => "UAC",
            (Lang::En, ControlCapability::ReadOnly) => "ReadOnly",
            (Lang::En, ControlCapability::SystemProtected) => "Protected",
            (Lang::En, ControlCapability::PolicyManaged) => "Policy",
            (Lang::Zh, ControlCapability::Toggleable) => "可切换",
            (Lang::Zh, ControlCapability::ElevationRequired) => "需提权",
            (Lang::Zh, ControlCapability::ReadOnly) => "只读",
            (Lang::Zh, ControlCapability::SystemProtected) => "系统保护",
            (Lang::Zh, ControlCapability::PolicyManaged) => "策略托管",
        }
    }

    pub fn acl_state(self, state: AclState) -> &'static str {
        match (self.lang, state) {
            (Lang::En, AclState::Granted) => "Granted",
            (Lang::En, AclState::NotGranted) => "Not granted",
            (Lang::En, AclState::Unknown) => "Unknown",
            (Lang::Zh, AclState::Granted) => "已授权",
            (Lang::Zh, AclState::NotGranted) => "未授权",
            (Lang::Zh, AclState::Unknown) => "未知",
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
}
