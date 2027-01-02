import { getLocaleMeta, type Lang } from '../i18n';
import type { ReleaseInfo } from '../types/boottime';

export interface WhatsNewRelease {
  version: string;
  date: string;
  highlights: Partial<Record<Lang, string[]>> & { 'en-US': string[] };
}

export function getReleaseHighlights(release: WhatsNewRelease, lang: Lang): string[] {
  for (const candidate of getLocaleMeta(lang).fallbackChain) {
    const items = release.highlights[candidate];
    if (items && items.length > 0) {
      return items;
    }
  }
  return release.highlights['en-US'];
}

export const APP_VERSION = '4.0.0-beta3';

export const WHATS_NEW_RELEASES: WhatsNewRelease[] = [
  {
    version: '4.0.0-beta3',
    date: '2027-01-02',
    highlights: {
      'en-US': [
        '**Startup Manager Filter & Advanced Toggle Animations (#31)**: Upgraded **Show system & advanced autoruns** to a WinUI 3 elastic switch (`win-switch`), added soft entrances for source coverage and filter chips, smooth capped (first 12 rows) staggered table/empty-state filter transitions, an animated scanning pill, and subtle opacity feedback while refreshing (honoring reduced motion).',
        '**Hover Icon Micro-Motion on Custom Buttons (#30)**: Added a `shield-off` hover swing micro-motion and `data-icon-host` wiring to **Revoke Read-Only Access**, the active slowdown filter button, and modal action links.',
        '**Transparency System-Off Hint Only in On Mode (#32)**: Restricted the Windows transparency-off notice so it smoothly expands via `CollapsibleSection` only when BootTime is explicitly set to **On** while Windows Transparency is off, staying quiet in **System** and **Off** modes.',
      ],
      'zh-CN': [
        '**优化开机项管理页筛选与切换系统启动项动画（#31）**：将「显示系统与高级自启项」升级为 WinUI 3 弹性开关（`win-switch`），为来源覆盖卡片与筛选芯片加入柔和入场，筛选切换时对表格与空状态应用轻度淡入上浮（限制首屏前 12 行保证 200+ 项流畅），扫描徽章平滑出现且列表支持扫描期透明度过渡（完整尊重减弱动画设置）。',
        '**补齐自定义按钮悬停图标微动效（#30）**：新增 `shield-off` 悬停摆动微动效，并为 **Revoke Read-Only Access** 按钮、「存在观测拖慢」激活态按钮及弹窗动作链接补充 `data-icon-host`。',
        '**仅在手动开启透明时显示系统透明关闭提示（#32）**：收紧提示条条件，改为仅在 BootTime 设为「开启（On）」且 Windows 系统透明关闭时通过 `CollapsibleSection` 平滑展开提示；「跟随系统（System）」与「关闭（Off）」模式下不再打扰。',
      ],
    },
  },
  {
    version: '4.0.0-beta2',
    date: '2027-01-02',
    highlights: {
      'en-US': [
        '**Beta / Pre-release Update Channel (#29)**: Added an opt-in **Receive beta (pre-release) updates** toggle in **Settings & AI** (off by default, persisted in SQLite). When enabled, update checks query `/releases?per_page=20` and select the highest SemVer non-draft release including pre-releases; **About** and the update modal display clear **Beta channel** / **Beta / Pre-release** badges. CLI now also supports `boottime update --prerelease`.',
        '**Windows Transparency System-Off Hint**: Added an inline notice under **Settings → Visual Effects → Transparency Effects** when Windows\'s system Transparency Effects toggle is off, explaining that native Mica depends on the OS switch and linking directly to Windows Visual Effects Settings.',
      ],
      'zh-CN': [
        '**新增「接收测试版（Beta / Pre-release）更新」开关（#29）**：在 **设置与 AI 访问** 中新增默认关闭的测试版更新通道开关（持久化至本地 SQLite）。开启后检查更新改查 `/releases?per_page=20`，按 SemVer 自动选出包含预发行版在内的最高非草稿版本；**关于**页与更新弹窗会清晰展示「测试版通道」与「测试版」徽章。CLI 同步支持 `boottime update --prerelease`。',
        '**透明效果系统总开关关闭提示**：当 Windows 系统的「透明效果」总开关处于关闭状态且 BootTime 未设为「关闭」时，在设置项下方显示说明提示，解释原生 Mica 依赖系统开关并提供跳转至 Windows 视觉效果设置的快捷链接。',
      ],
    },
  },
  {
    version: '4.0.0-beta1',
    date: '2027-01-02',
    highlights: {
      'en-US': [
        '**Custom Argus-Style Fluent Installer & Updater (#11)**: Replaced the default NSIS MUI2 wizard with a per-monitor DPI-aware Fluent installer, updater, and uninstaller supporting Windows light/dark mode, Windows 11 DWM title bar coloring, GDI+ rounded buttons, streamlined progress view during in-app updates, and custom uninstall checkboxes for removing user data and restoring Event Log ACLs (never re-enabling disabled startup items).',
        '**Unified Settings Card Headers & Redesigned ACL Card (#28)**: Unified **Local History Database**, **Diagnostic Logs**, **AI Access (MCP)**, and **Event Log Read-Only Access** around vertically stacked right-aligned action buttons, merged the mutually exclusive Grant/Revoke buttons into a single state-aware button, moved the ACL status badge next to the title, and consolidated backup status into one clean bottom strip.',
        '**GitHub Pre-Release Support**: Tags containing `-` (like `v4.0.0-beta1`) are now automatically published as GitHub Pre-releases.',
      ],
      'zh-CN': [
        '**全新类 Argus 自定义 Fluent 安装/更新/卸载界面（#11）**：摆脱默认 NSIS MUI2 向导，升级为支持 Per-Monitor DPI 缩放、自动跟随 Windows 深浅色与标题栏配色、GDI+ 圆角主按钮的自定义界面；应用内更新保持简洁进度条，卸载确认页内嵌「删除用户数据」与「恢复事件日志 ACL」两个复选框（严格承诺绝不重新启用已禁用的启动项）。',
        '**统一设置页卡片排版并重设计事件日志权限卡片（#28）**：将**本地历史数据库**、**诊断日志**、**AI 访问（MCP）**与**事件日志只读访问权限**统一为左侧图标/标题/描述、右侧纵向等宽操作按钮列；事件日志权限卡片将互斥的授予/撤回合并为随状态切换的单按钮，状态徽章移至标题旁，下方收敛为一条备份与撤回说明栏。',
        '**支持 GitHub Pre-release 预发行版**：发布工作流自动将包含 `-` 的标签（如 `v4.0.0-beta1`）标记为 Pre-release。',
      ],
    },
  },
  {
    version: '3.10.1',
    date: '2027-01-01',
    highlights: {
      'en-US': [
        '**Windows 11 Standard Mica Backdrop (#27)**: Fixed the black sidebar and subtle transparency by disabling `tao`\'s legacy blur-behind, extending the DWM frame into the full client area (`DwmExtendFrameIntoClientArea`), applying standard `DWMSBT_MAINWINDOW` Mica with synced `DWMWA_USE_IMMERSIVE_DARK_MODE` and explicit `Color(0, 0, 0, 0)` background, and tuning surface opacity to match Windows 11 Settings.',
        '**Auto-Hide Scrollbar Hover Fix (#26)**: Moved primary scrolling from the root viewport to the `<main>` content pane, removed the inverted `body:hover` scrollbar rule, and added WinUI 3-style scroll-activity and scrollbar-edge proximity detection so auto-hidden scrollbars appear cleanly on scroll, hover, and drag (LTR & RTL).',
        '**What\'s New Hover Highlight (#25)**: Removed the static highlight pinned to the first feature card; all cards now rest uniformly and reveal Argus-style grouped accent borders, subtle background tints, colored titles, and top-left accent bars only on hover or focus.',
      ],
      'zh-CN': [
        '**修复 Windows 11 标准 Mica 透明效果与侧边栏变黑（#27）**：禁用与 Mica 冲突的旧版 `DwmEnableBlurBehindWindow`，通过 `DwmExtendFrameIntoClientArea(-1)` 将 DWM 帧扩展至整个客户区，应用与 Windows 11「设置」一致的标准 `DWMSBT_MAINWINDOW` Mica、同步深浅色与全透明背景 `Color(0, 0, 0, 0)`，并下调表面层不透明度使壁纸微透质感自然呈现。',
        '**修复自动隐藏滚动条悬停反转（#26）**：将主滚动容器从文档视口迁移至 `<main>`，移除导致鼠标移到滚动条上反而消失的错误规则，改为贴近 WinUI 3 的滚动激活与右边缘（RTL 为左边缘）靠近感应，保证滚轮滚动、悬停与拖动时滚动条稳定显示。',
        '**修复 What\'s New 特性卡片高亮时机（#25）**：移除第一张卡片的固定绿框高亮，所有卡片静默态保持一致，仅在鼠标悬停或聚焦时展示类 Argus 的分组色边框、淡色底纹、高亮标题与左上角顶部短色条。',
      ],
    },
  },
  {
    version: '3.10.0',
    date: '2027-01-01',
    highlights: {
      'en-US': [
        '**Multi-Select Boot Type Filter (#24)**: Added an interactive boot-type filter bar (`All`, `Cold Boot`, `Fast Startup`, `Hibernate Resume` with live counts) above the Boot Time Trend chart in **Overview**. Filtering runs before the `Last 7` / `Last 12` / `All` window slice, with smart multi-select toggling and an empty-state reset button.',
        '**Single-Row What\'s New Tabs & Argus-Style Cards (#23)**: Folded version history tabs into a single `ResizeObserver`-measured row with a `More (N)` Fluent popover while pinning the current app version on row 1, and upgraded release notes into grouped count pills and staggered animated feature cards.',
        '**Live Update Progress in About Page (#22)**: Shared `<UpdateProgressBanner>` between the update modal and **About → Software Updates** so downloading, verifying, and launching progress remains visible inline even after closing the modal.',
        '**Windows Visual Effects & Balanced Settings (#21)**: Added **Transparency & Mica** (`System / On / Off`) and **Scrollbar Display** (`System / Always Show / Auto-Hide`) controls backed by Windows registry detection (`EnableTransparency`, `DynamicScrollbars`) and native Windows 11 22H2+ Mica backdrop, plus balanced full-width Settings cards and a shortcut to Windows Visual Effects Settings.',
        '**Elevated History JSON Import & Split Logs Card (#20)**: Replaced WebView2 `<input type="file">` with a native STA Win32 `IFileOpenDialog` and server-staged Tauri IPC commands so History JSON import works reliably in administrator mode, and split **Local History Database** and **Diagnostic Logs** into dedicated cards.',
      ],
      'zh-CN': [
        '**开机趋势图多选启动类型筛选（#24）**：在**总览**开机耗时趋势图上方新增带实时计数的启动类型筛选栏（全部 / 冷启动 / 快速启动 / 休眠恢复），支持智能多选并在截取最近 7 / 12 次或全部窗口前先完成过滤，同时提供空状态一键重置。',
        '**单行折叠更新日志标签与类 Argus 卡片（#23）**：通过 `ResizeObserver` 将版本历史标签自适应折叠为单行并收纳进 `More (N)` Fluent 弹出菜单（当前版本始终固定在第一行），同时将更新说明升级为分组计数徽章与错落浮入的特性卡片。',
        '**关于页实时显示更新进度条（#22）**：在更新弹窗与**关于 → 软件更新**之间复用 `<UpdateProgressBanner>`，关闭弹窗后仍可在关于页内联查看下载、校验与启动安装器的实时进度。',
        '**对齐 Windows 视觉效果与设置页布局优化（#21）**：新增**透明度与云母效果（Mica）**（跟随系统 / 开启 / 关闭）和**滚动条显示**（跟随系统 / 始终显示 / 自动隐藏），接入系统注册表检测与 Windows 11 22H2+ 原生 Mica 背景，并重排设置页为统一全宽卡片及补充系统视觉效果设置快捷入口。',
        '**修复管理员模式下导入历史 JSON 与拆分日志卡片（#20）**：改用原生 STA Win32 `IFileOpenDialog` 与服务端暂存 Tauri IPC 命令替代 WebView2 文件选择器，彻底解决提权运行下导入静默失败问题，并将**本地历史数据库**与**诊断日志**拆分为独立卡片。',
      ],
    },
  },
  {
    version: '3.9.0',
    date: '2027-01-01',
    highlights: {
      'en-US': [
        '**History JSON Import with Conflict Resolution (#9)**: Exported History Archives (`v1` lossless format with full Shell-Core attributions & startup snapshots, plus backward-compatible legacy `v0` exports) can now be imported back into BootTime from **Settings & AI → Import History JSON** or via CLI (`boottime import <file> [--on-conflict keep|overwrite] [--dry-run]`). Automatically plans new, identical, and conflicting records in a single SQLite transaction and opens an interactive conflict dialog letting you choose **Keep Local Data** or **Overwrite Local**.',
        '**Argus-Style Fluent GUI Animations (#10)**: Added a native WinUI 3 / Argus-inspired motion system featuring a gliding sidebar selection indicator across all navigation items, sliding segmented control pills, elastic ToggleSwitch thumbs (hover grow + press stretch), directional page transitions, smooth dependent-settings collapse/expand, animated chart bars & tooltips, and crisp Web Animations icon micro-motions (with RTL support). Configurable under **Settings & AI → Interface Animations** (`System / On / Off`) with full `prefers-reduced-motion` support.',
        '**Core Architecture & Reliability Modernization**: Consolidated application orchestration into `boottime-app`, introduced versioned `HistoryArchive` (`ADR-0007`) and batched SQLite ingestion, centralized `LocaleCatalog` localization, unified STA-isolated Win32 shell/COM handling, and added an offline-tested `UpdateRunner` with fail-closed SHA-256 staging.',
      ],
      'zh-CN': [
        '**支持历史数据 JSON 导入与冲突处理（#9）**：现在可以在 **设置与 AI 访问 → 导入历史 JSON** 或通过 CLI（`boottime import <file> [--on-conflict keep|overwrite] [--dry-run]`）导入导出的历史存档（支持包含完整 Shell-Core 归因与全量启动项快照的 `v1` 无损存档，并完全向后兼容 `v3.8.0` 及以前的 `v0` 旧版导出）。在单次 SQLite 事务内自动规划新增、相同与冲突记录，遇到冲突时弹出交互式对比对话框，支持自由选择「保留本地数据」或「导入覆盖本地」。',
        '**新增类 Argus 的 Windows 11 Fluent 动效系统（#10）**：全面引入顺滑克制的界面与图表动画，包括跨主/底部导航平滑滑动的垂直选中指示条、分段控件滑动选中块、WinUI 3 弹性开关滑块（悬停放大 + 按压拉伸）、方向性页面切换、父子设置平滑展开/收起、图表柱条与悬浮提示过渡以及支持 RTL 镜像的图标悬停微动效；在 **设置与 AI 访问 → 界面动画** 中支持「跟随系统 / 开启 / 关闭」，完整尊重系统减弱动画偏好。',
        '**底层架构与稳定性深化**：统一抽象应用协调层 `boottime-app`、版本化历史存档 `HistoryArchive`（`ADR-0007`）与单事务批量入库、集中式多语言目录 `LocaleCatalog`、STA 线程隔离的 Win32 Shell/COM 封装以及具备 fail-closed SHA-256 校验的 `UpdateRunner`。',
      ],
    },
  },
  {
    version: '3.8.0',
    date: '2027-01-01',
    highlights: {
      'en-US': [
        '**Multi-boot startup timing correlation, Winlogon phase fix & jump-to-item UX (#4)**: Startup Manager now aggregates Event 101–103 slowdown delays and newest-first Shell-Core Run-key launch durations across the last 20 boots—matching Overview\'s slowdown ranking so items like `ClipRenew.exe` no longer show `—` when the latest boot had no slowdown. Added Windows 10/11 Event 100 v2 Winlogon phase derivation, omitted permanently unreported `Shell startup` rows, upgraded the **Manage item** button, and added automatic filter clearing + smooth scroll-to-row focus.',
        '**New keyboard shortcuts, mouse Back/Forward navigation & cleaner About layout (#5)**: Added `Ctrl+W` to close BootTime, `Esc` to minimize BootTime (closes open dialogs or blurs focused inputs first), browser-like mouse Back/Forward side buttons (plus `Alt+←` / `Alt+→`) backed by an in-app navigation history stack, and separated **Architecture & Runtime** and **Keyboard & Mouse Shortcuts** into dedicated full-width cards on the About page.',
        '**Cleaner Settings UI & automatic Windows Settings sync (#18)**: Removed redundant dependency/registration/auto-check badges and the inconsistent one-click enable button, hid child notification controls whenever the parent post-boot check is turned off, and automatically synced Startup/Notification state on window focus, visibility restore, and live polling while Settings is open.',
      ],
      'zh-CN': [
        '**修复启动项耗时缺失、Winlogon 阶段解析与「前往管理」跳转定位（#4）**：开机项管理现与总览排行保持一致，跨最近 20 次开机聚合 Event 101–103 拖慢延迟并按时间倒序回填 Shell-Core Run 键启动交接耗时，避免最近一次无拖慢时出现 `—`；补齐 Windows 10/11 Event 100 v2 的 Winlogon 阶段耗时解析并隐藏系统不上报的空 `Shell 启动阶段` 行；强化「前往管理」按钮点击反馈，并在跳转时自动清除冲突筛选条件且平滑滚动定位到目标行。',
        '**新增快捷键、鼠标侧键前进/后退与关于页排版优化（#5）**：新增 `Ctrl+W` 关闭窗口、`Esc` 最小化窗口（弹窗打开时优先关闭弹窗，输入框聚焦时先失焦）、支持鼠标后退/前进侧键（及 `Alt+←` / `Alt+→`）按应用内浏览历史栈切换页面，并将关于页中的「架构与运行环境」与「快捷键与鼠标导航」拆分为独立的全宽卡片。',
        '**清理设置页冗余标签并自动同步 Windows 系统设置（#18）**：移除子设置旁的冗余依赖/注册/自动检测状态标签及不一致的一键开启按钮，父开关关闭时直接收起子设置项；切回 BootTime 窗口或在设置页停留时自动同步 Windows 启动项与通知状态，无需手动点击刷新。',
      ],
    },
  },
  {
    version: '3.7.2',
    date: '2027-01-01',
    highlights: {
      'en-US': [
        '**Supplementary degradation reason (#19)**: Parses Windows Event 100/300 rolling-baseline degradation metadata (`BootDegradationDelta`, step/gradual flags, root-cause flag) and explains why a boot was flagged **Degraded** (relative to preceding boots, not all-time max) in the trend chart hover tooltip, Waterfall view banner, CLI output, and MCP JSON.',
        '**Full-column hover & cursor-following tooltip in Boot Trend Chart (#16)**: Hovering or clicking anywhere along a bar\'s full vertical column now selects that boot with zero gaps or flicker—even for short bars beside tall outliers—and the detail popover smoothly follows your cursor with automatic edge clamping.',
        '**Clearer MainPath vs PostBoot bar distinction (#17)**: Upgraded all 8 accent presets and Windows 11 system accents (including Gray and Cyan) with high-contrast PostBoot pairings, added a subtle diagonal hatch pattern with a crisp 1 px segment seam, matched legend/bar opacity 1:1, and introduced 2-tier stacked-bar legend icons so lower vs upper segments are unmistakable at a glance.',
      ],
      'zh-CN': [
        '**为「偏慢异常 / Degraded」补充原因说明（#19）**：新增解析 Windows Event 100/300 的滚动基线退化详情（`BootDegradationDelta`、突发/渐进变慢与根因标记），在趋势图悬浮卡片、单次剖析页顶部横幅、CLI 输出与 MCP JSON 中明确说明 Windows 是相对前几次开机基线判定异常（而非与历史最长对比），并展示较基线变慢耗时与关联拖慢项。',
        '**优化开机趋势图鼠标悬浮交互（#16）**：将柱状图悬浮与点击热区扩展至整列垂直空间且相邻列无缝衔接，彻底消除在短柱子或柱间移动时的闪烁与难选中问题；详情卡片改为跟随鼠标位置动态展示并自动贴边防溢出。',
        '**增强柱状图两阶段颜色与图例区分度（#17）**：为全部 8 套主题色及 Windows 11 系统色（特别是灰色与青色系）重新配对高对比度「桌面后 (PostBoot)」色彩，叠加斜纹纹理与 1px 分隔缝、消除图例与柱体透明度不一致，并将图例升级为上下两段微缩堆叠柱图标，一眼区分上下阶段。',
      ],
    },
  },
  {
    version: '3.7.1',
    date: '2027-01-01',
    highlights: {
      'en-US': [
        '**Disabled default browser right-click menu (#12)**: Suppressed the WebView2 browser context menu across the desktop interface for a cleaner native feel, while preserving Cut/Copy/Paste inside editable text fields.',
        '**Adaptive X-axis date ticks in Boot Trend Chart (#13)**: When viewing `All` boot records with many entries, the chart now automatically switches tick units (per-boot `MM/DD` → thinned daily/weekly `MM/DD` → monthly `YYYY/MM` → yearly `YYYY`), adds axis tick marks, and scales bar width & indicator dots so labels never overlap.',
        '**Developer `Makefile`**: Added a cross-platform root `Makefile` (`make help`, `make ci`, `make build`, `make clean`, `make distclean`, and more) for streamlined local builds, verification, and artifact cleanup.',
      ],
      'zh-CN': [
        '**禁用桌面端默认右键菜单（#12）**：拦截非编辑区域的 WebView2 浏览器默认右键菜单，提升原生桌面体验，同时保留文本输入框内的剪切/复制/粘贴菜单。',
        '**修复开机趋势图 `All` 视图下日期刻度重叠（#13）**：记录较多时自动按时间跨度切换刻度单位（单次 `MM/DD` → 抽稀按日/按周 `MM/DD` → 按月 `YYYY/MM` → 按年 `YYYY`），补充坐标刻度线并自适应缩放柱宽与类型圆点，彻底告别日期挤压重叠。',
        '**新增跨平台 `Makefile`**：在仓库根目录提供 `make help`、`make ci`、`make build`、`make clean`、`make distclean` 等快捷命令，简化本地开发、校验与构建物清理流程。',
      ],
    },
  },
  {
    version: '3.7.0',
    date: '2026-12-31',
    highlights: {
      'en-US': [
        '**Fast Startup & Hibernate Resume recording (#14, #15)**: Captures Fast Startup (`BootType = 1`) and Hibernate Resume (`BootType = 2`) cycles from `Diagnostics-Performance` Event 300 and `Power-Troubleshooter` Event 1, paired strictly with `Kernel-Boot` Event 27 (and Event 30 firmware handoff) so ordinary sleep/wake stays out of boot history. Displays dedicated resume phases (BIOS/UEFI, Hibernate File Read, Driver Init, Device Resume) in the waterfall chart and preserves Shell-Core Run-key attribution on Fast Startup.',
        '**Fixed Fast Startup notifications & pending-boot anchor (#15)**: Current boot detection now prefers the latest `Kernel-Boot` Event 27 when it is newer than `Win32_OperatingSystem.LastBootUpTime`, so Fast Startup cycles properly trigger post-boot briefing Toasts instead of being skipped as already recorded.',
        '**Optional Hibernate Resume briefing notifications (#14)**: Added an opt-in **Hibernate Resume Briefing** switch in **Settings & AI** (and `boottime background enable-hibernate-notify` / `disable-hibernate-notify` in CLI). Registers a non-elevated Windows Scheduled Task (`BootTime Hibernate Resume`, triggered by `Power-Troubleshooter` Event 1 → `BootTime.exe --post-resume`) that follows the parent Startup Task toggle in lockstep and is cleanly removed on uninstall.',
        '**Removed legacy PowerShell v2 module**: Deleted the deprecated PowerShell 7 implementation (`src/BootTime/`, `tests/`, `build.ps1`, `PSScriptAnalyzerSettings.psd1`) and cleaned up obsolete repository references now that BootTime runs natively on Rust and Tauri.',
      ],
      'zh-CN': [
        '**完整支持快速启动与休眠恢复记录（#14、#15）**：新增解析 `Diagnostics-Performance` Event 300 与 `Power-Troubleshooter` Event 1，并与 `Kernel-Boot` Event 27（`BootType = 1/2`）及 Event 30 固件耗时严格配对，既能准确记录快速启动与休眠恢复，又不会把普通睡眠唤醒混入开机历史；瀑布图新增展示休眠文件读取、驱动与设备恢复等阶段，并保留快速启动后的 Shell-Core 自启动项归因。',
        '**修复快速启动不弹开机通知与当前开机锚点不更新（#15）**：当最新 `Kernel-Boot` Event 27 晚于 `Win32_OperatingSystem.LastBootUpTime` 时自动以 Event 27 作为本次开机锚点，彻底解决快速启动后被误判为“上次开机已通知”而跳过弹窗的问题。',
        '**新增可选「休眠恢复简报通知」（#14）**：在 **设置与 AI 访问**（以及 CLI `boottime background enable-hibernate-notify` / `disable-hibernate-notify`）中新增独立开关，按需注册免提权 Windows 计划任务（`BootTime Hibernate Resume`，由 `Power-Troubleshooter` Event 1 触发 `BootTime.exe --post-resume`），与父级开机检查任务保持联动并在卸载时自动清理。',
        '**移除旧版 PowerShell 7 模块实现**：彻底清理已废弃的旧版 PowerShell 代码与测试脚手架（`src/BootTime/`、`tests/`、`build.ps1`、`PSScriptAnalyzerSettings.psd1`）及相关仓库配置，全面聚焦原生 Rust / Tauri 架构。',
      ],
    },
  },
  {
    version: '3.6.3',
    date: '2026-12-31',
    highlights: {
      'en-US': [
        '**Fixed `Unknown` boot types (#2)**: Boot types are now read from the `System` log (`Microsoft-Windows-Kernel-Boot`, Event ID 27) and matched to Diagnostics-Performance Event 100 records, because Event 100 itself omits `BootType`. Resolved boot types are preserved across SQLite re-syncs even after `System` log rollover.',
        '**Added `Hibernate Resume` boot type**: Supports `BootType = 2` / `0x2` across core parsing, CLI, MCP prompts, notifications, trend chart, and badges.',
        '**Fixed real Windows Event 100 field names**: Added `BootIsDegradation` (previously `BootIsDegraded`) and `BootSmssInitTime` (previously `BootSMSSInitTime`), so degradation flags and SMSS timings populate on real Windows machines.',
        '**Fixed A/B Compare boot dropdown label**: Unclassified `unknown` boots are no longer mislabeled as `Fast Startup` in comparison selectors.',
      ],
      'zh-CN': [
        '**修复启动类型全部显示为 `Unknown` 的问题（#2）**：Windows 的 Event 100 XML 本身不包含 `BootType` 字段，现改为从 `System` 日志的 `Microsoft-Windows-Kernel-Boot`（Event ID 27）读取并与 Event 100 按启动时间窗口匹配；已识别的启动类型在 SQLite 中不会被后续 `unknown` 覆盖。',
        '**新增「休眠恢复 / Hibernate Resume」分类**：完整支持 `BootType = 2` / `0x2`，覆盖核心解析、CLI、MCP 提示、通知、趋势图与徽标。',
        '**修复 Windows 真实 Event 100 字段名**：兼容 `BootIsDegradation`（此前误写为 `BootIsDegraded`）与 `BootSmssInitTime`（此前大小写为 `BootSMSSInitTime`），正确还原降级标记与 SMSS 耗时。',
        '**修复对比页下拉框显示错误**：`unknown` 记录不再被误标为「快速启动」。',
      ],
    },
  },
  {
    version: '3.6.2',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        '**Fixed `Checking...` staying stuck on launch**: Prevented the background live refresh from cancelling the automatic startup update check, and moved the GitHub Release fetch outside the SQLite lock.',
        '**Fixed CLI in-place updates (#7)**: Switched CLI NSIS updates from silent `/S /UPDATE` to visible `/P /UPDATE` (zero-click progress bar, auto-closes without opening the GUI) and automatically requests UAC (`runas`) when an elevated `BootTime.exe` is running.',
        '**Added rotating diagnostic logs & Export Logs (#6)**: BootTime now writes size-capped rotating logs (`logs/boottime.log`, 1 MiB + `.1` backup) for lifecycle, ACL, update, and post-boot events. Click **Export Logs** in **Settings & AI** to save a timestamped `.log` bundle (including any update-helper error log) to **Downloads**.',
      ],
      'zh-CN': [
        '**修复启动后更新按钮一直卡在 `Checking...` 的问题**：防止后台刷新覆盖 `updateSettings` 时取消自动检测请求，并将 GitHub Release 网络请求移出 SQLite 锁。',
        '**修复 CLI 更新失败（#7）**：CLI 触发的 NSIS 更新从静默 `/S /UPDATE` 改为可见的 `/P /UPDATE`（无向导进度条、自动关闭且不拉起 GUI）；检测到有管理员权限 `BootTime.exe` 正在运行时自动请求 UAC 提权执行更新。',
        '**新增旋转诊断日志与一键导出（#6）**：记录启动、ACL 授权/撤回、更新与开机任务等关键事件（`logs/boottime.log`，单文件 1 MiB 自动轮转）；可在 **设置与 AI 访问** 中点击 **「导出日志」** 一键保存到 **Downloads** 目录。',
      ],
    },
  },
  {
    version: '3.6.1',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        '**Improved History JSON export UX (#3)**: Exports now read directly from SQLite (no redundant telemetry sync) and save a timestamped file (`boottime-history-YYYYMMDD-HHMMSS.json`) directly to **Downloads** without overwriting previous exports.',
        'The **Export History JSON** button immediately locks and shows a spinning **Exporting…** state to prevent accidental duplicate clicks.',
        'Displays a persistent **Exported to** banner with the full selectable path, file size, **Show in Folder** (highlights the file in File Explorer), and **Copy Path** buttons.',
      ],
      'zh-CN': [
        '**优化历史记录导出体验（#3）**：导出直接读取本地 SQLite（跳过冗余事件日志同步），并以带时间戳的文件名（`boottime-history-YYYYMMDD-HHMMSS.json`）直接保存到 **下载（Downloads）** 目录，自动避免重名覆盖。',
        '点击 **导出历史 JSON** 后立即禁用按钮并显示旋转 **「正在导出…」** 状态，彻底避免误以为卡死导致连点导出多份。',
        '导出完成后显示持久的 **「已导出至」** 提示条，包含可选中的完整路径、文件大小、**「打开所在文件夹」**（在资源管理器中高亮定位）以及 **「复制路径」** 按钮。',
      ],
    },
  },
  {
    version: '3.6.0',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        '**One-click in-place updates**: GUI upgrades now run NSIS with `/P /UPDATE /R` (progress bar only, skipping uninstall & wizard pages, then auto-restarting BootTime); CLI updates run `/S /UPDATE` silently; `install.ps1` auto-upgrades existing installs in place with `/P /UPDATE`; and NSIS hooks preserve PATH, identity, and settings during updates.',
        '**Active Event Log Read-Only Access revocation**: Settings now features **Revoke Read-Only Access** whenever access is granted (even without a saved backup file), stripping only your user ACE or restoring from backup with automatic UAC elevation.',
        '**Instant cache-first launch & first-run progress bar**: Existing databases open immediately while live telemetry refreshes in the background (spinning **Refresh** icon), and first-time empty initialization displays a live stage progress bar (`InitProgressView`). Auto-update popups wait until initialization finishes.',
        '**Instant `Show system & advanced autoruns` toggle**: Full startup inventory is scanned once and filtered instantaneously on the client with zero blank stall.',
        '**Native desktop text behavior**: Disabled accidental text selection across UI chrome while keeping inputs, textareas, and selectable blocks editable.',
      ],
      'zh-CN': [
        '**一键原位更新**：桌面端更新改为传递 `/P /UPDATE /R`（仅显示进度条，跳过卸载与安装向导并自动重启 BootTime）；CLI 更新采用 `/S /UPDATE` 静默原位升级；`install.ps1` 检测到已安装时自动以 `/P /UPDATE` 原位覆盖；NSIS 钩子在升级期间保留 PATH、身份与用户设置。',
        '**主动撤回事件日志只读权限**：设置页的 **「撤回只读访问权限」** 按钮在已授权状态下随时可用（即使无备份文件也会安全移除当前用户 ACE，支持自动 UAC 提权），无需卸载 BootTime。',
        '**缓存优先秒开与首次初始化进度条**：已有本地库时立即渲染旧数据并在后台刷新（左下角 **刷新** 图标旋转）；首次空库初始化显示实时阶段进度条，并推迟自动更新弹窗避免遮挡。',
        '**`显示系统与高级自启动项` 即时切换**：后台一次性拉取全量清单，前端毫秒级过滤，告别漫长空窗期。',
        '**原生桌面端防误选**：禁用界面文字选中，仅保留输入框与编辑区的文本选择能力。',
      ],
    },
  },
  {
    version: '3.5.2',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        'Fixed Windows 11 **System > Notifications** toggle staying Off or reverting from the detail page: removed the synthetic `ShowInActionCenter` stub, added automatic cleanup of legacy stubs, moved Start Menu `.lnk` AUMID stamping onto an STA COM thread with `SHChangeNotify`, added one-time silent popup-suppressed WPN handler registration, switched status detection to live WinRT `ToastNotifier::Setting()`, and kept **Repair Registration** always accessible.',
        'Added **"Always run as Administrator on launch"** in Settings with a live privilege badge and one-click **"Restart as Administrator"** action. Uses UAC self-elevation with `--no-auto-elevate` only on interactive launch so background `--post-boot` logon checks are never blocked by Windows.',
        'Refined the bottom-left **Refresh** timestamp subtitle to a smaller, softer `9.5px` muted style across Light and Dark themes.',
      ],
      'zh-CN': [
        '修复 Windows 11 **系统 > 通知** 开关显示关闭且从详情页返回后回弹的问题：移除预创建的 `ShowInActionCenter` 占位键并自动清理旧版本残留键，将开始菜单 `.lnk` 的 AUMID 写入改为独立 STA COM 线程并触发 `SHChangeNotify`，新增一次性静默 WPN 通知处理器注册，状态检测改为实时读取 WinRT `ToastNotifier::Setting()`，并让 **修复注册信息** 按钮始终可用。',
        '在设置中新增 **「启动时始终以管理员身份运行」** 选项，附带实时权限状态徽章与一键 **「以管理员身份重启」** 按钮；采用仅限交互启动时的 UAC 自我提权（含 `--no-auto-elevate` 防循环），确保开机 `--post-boot` 检测不被 Windows 拦截。',
        '优化左下角 **刷新** 按钮下方的时间戳小字，在浅色与深色主题下改为更小、更柔和的 `9.5px` 弱化样式。',
      ],
    },
  },
  {
    version: '3.5.1',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        'Fixed Windows in-app and CLI updates: switched NSIS installer launch to native `ShellExecuteW` (with STA COM init), removed PowerShell 7 `PSModulePath` inheritance, added zero-dependency Rust FIPS 180-4 SHA-256 verification, and switched HTTP/ZIP helpers to pure `.NET` APIs (eliminating `Get-FileHash` / `Expand-Archive` errors).',
        'Added a live download progress bar (`%` and bytes) in the Update modal and fixed background page scroll bleed via `createPortal` + non-passive wheel/touch guards.',
        'Fixed the NSIS setup executable icon with a canonical DIB/BMP `icon.ico` and explicit `installerIcon` / `uninstallerIcon` settings.',
        'Filtered Release Notes / What\'s New in both Desktop and CLI to display only the active language, and showed the full version badge next to the top-left sidebar icon.',
      ],
      'zh-CN': [
        '修复桌面端与 CLI 自动更新：NSIS 安装包改为原生 `ShellExecuteW` 启动（含 STA COM 初始化），清除 PowerShell 7 继承的 `PSModulePath`，新增纯 Rust FIPS 180-4 SHA-256 校验并改用纯 `.NET` HTTP/解压 API（彻底解决 `Get-FileHash` / `Expand-Archive` 报错）。',
        '更新弹窗新增实时下载进度条（百分比与已下载字节数），并通过 `createPortal` + 非 passive 滚轮/触摸边界拦截修复背景页滚动穿透。',
        '重新生成标准 DIB/BMP `icon.ico` 并配置 `installerIcon` / `uninstallerIcon`，修复 NSIS 安装包缺失 BootTime 图标的问题。',
        '桌面端与 CLI 的更新说明 / What\'s New 改为仅显示当前选定语言，并在左上角图标旁显示完整版本号。',
      ],
    },
  },
  {
    version: '3.5.0',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        'Added **8 selectable Fluent accent palettes** (**Red, Orange, Yellow, Green, Cyan, Blue** default, **Purple, Magenta**) that dynamically update charts, waterfall bars, buttons, toggles, and focus indicators in Light & Dark modes.',
        'Added **Windows 11 system color sync** (**Personalization > Colors**) with live refresh on window focus and quick `ms-settings:colors` shortcut — automatically hidden on Windows 10.',
        'Fixed PowerShell one-line installers (`irm ... | iex`) across both Windows PowerShell 5.1 and PowerShell 7+.',
      ],
      'zh-CN': [
        '新增 **8 个可选主题色系**（**红 / 橙 / 黄 / 绿 / 青 / 蓝（默认） / 紫 / 品红**），浅色与深色模式下趋势图、瀑布图、按钮、开关及焦点指示器均实时联动。',
        '新增 **与 Windows 11 系统色系同步**（读取「个性化 > 颜色」），切回窗口自动刷新并提供 `ms-settings:colors` 快捷入口；Windows 10 下自动隐藏该选项。',
        '修复 PowerShell 一行安装脚本（`irm ... | iex`）在 Windows PowerShell 5.1 与 PowerShell 7+ 下的解析报错问题。',
      ],
    },
  },
  {
    version: '3.4.1',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        'Added a compact **last refreshed timestamp** (`HH:mm:ss` today, `MM/DD HH:mm` earlier, full datetime tooltip on hover) on the bottom-left **Refresh** button.',
        'Automatically runs refresh on **every app launch** with visible accent-colored spinning icon feedback on both launch and manual refresh, and refreshes open boot detail and comparison panels.',
      ],
      'zh-CN': [
        '在左下角 **刷新** 按钮下方新增紧凑的 **上次刷新时间** 小字（当天显示 `HH:mm:ss`，跨天显示 `MM/DD HH:mm`，悬停显示完整日期时间）。',
        '每次启动应用时 **自动运行刷新**，启动与手动刷新期间刷新图标均会以主题强调色持续旋转，并联动刷新当前打开的单次剖析与 A/B 对比视图。',
      ],
    },
  },
  {
    version: '3.4.0',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        'Added **Software Updates** and **What\'s New** right inside the About page with detected install edition (`Full Desktop` vs `Portable`).',
        'Added transparent **auto-check on launch** popup modal showing version diff, parsed release notes, **Remind Later**, and **Don\'t remind me for this version** (toggleable in Settings).',
        'Added edition-aware `boottime update` CLI command (`--check`, `--yes`, `--version`, `--edition`, `--json`) with fail-closed `SHA256SUMS.txt` verification.',
        'Added allowlisted external GitHub link launching via native Windows shell.',
      ],
      'zh-CN': [
        '在「关于」页新增 **检查更新** 与 **更新内容（What\'s New）** 卡片，自动识别安装形态（完整安装包 / 便携版）。',
        '新增启动时透明 **自动检测更新** 弹窗，展示版本差异、解析后的更新日志，支持 **稍后提醒** 与 **不再提示此版本**（可在设置中随时开关）。',
        '新增支持版本形态识别的 `boottime update` CLI 命令（`--check`、`--yes`、`--version`、`--edition`、`--json`），强制校验 `SHA256SUMS.txt`。',
        '新增受白名单保护的 GitHub 外部链接打开能力。',
      ],
    },
  },
  {
    version: '3.3.0',
    date: '2026-12-30',
    highlights: {
      'en-US': [
        'Added optional one-shot **post-boot duration briefing** Windows Toast notification summarizing total time, phase breakdown, delta vs. previous boot, and top delay.',
        'Added transparent parent/child toggles in **Settings & AI** showing the exact dependency between the logon startup check and briefing notifications.',
        'Registered BootTime `AppUserModelId`, PNG icon, and `boottime://` URI scheme so Windows **Apps > Startup** and **System > Notifications** display BootTime with its crisp icon.',
        'Moved bundled CLI into `bin/boottime.exe` in NSIS and Portable archives to eliminate Windows NTFS case-collision with `BootTime.exe`.',
      ],
      'zh-CN': [
        '新增可选的一次性 **开机时长简报** 原生 Windows Toast 通知，汇总总耗时、阶段拆解、与上次同类型启动对比及主要拖慢项。',
        '在 **设置与 AI 访问** 中以父子依赖方式透明展示「开机后检查任务」与「开机时长简报通知」两个开关。',
        '注册专属 `AppUserModelId`、图标与 `boottime://` 协议，使 Windows **应用 > 启动** 与 **系统 > 通知** 均能清晰显示 BootTime 图标。',
        '将安装包与便携包中的内置 CLI 移至 `bin/boottime.exe`，彻底解决 Windows NTFS 下与 `BootTime.exe` 的大小写冲突。',
      ],
    },
  },
  {
    version: '3.2.0',
    date: '2026-12-29',
    highlights: {
      'en-US': [
        'Streamlined sidebar footer to show **Refresh**, **Settings & AI**, and **About** only; moved theme and language controls into Settings.',
        'Added dedicated **About** page (`Ctrl+5`) with architecture info, keyboard shortcuts, privacy guarantees, and `MITNC-1.0` license.',
      ],
      'zh-CN': [
        '精简左下角导航栏，仅保留 **刷新**、**设置与 AI 访问** 与 **关于**；将主题与语言切换收进设置页。',
        '新增独立的 **关于** 页面（`Ctrl+5`），展示架构信息、快捷键、隐私卸载承诺与 `MITNC-1.0` 许可证。',
      ],
    },
  },
  {
    version: '3.1.0',
    date: '2026-12-29',
    highlights: {
      'en-US': [
        'Redesigned desktop UI with native Windows 11 Fluent / Mica styling, crisp vector icon, and refined Light/Dark contrast.',
        'Split one-line install scripts into separate **Full Desktop** and **CLI + MCP only** commands.',
      ],
      'zh-CN': [
        '桌面界面升级为贴近 Windows 11 原生的 Fluent / Mica 风格，重绘简洁矢量图标并优化浅深色对比度。',
        '拆分为独立的一行式 **完整版** 与 **仅 CLI + MCP 版** 安装命令。',
      ],
    },
  },
  {
    version: '3.0.0',
    date: '2026-12-28',
    highlights: {
      'en-US': [
        'First Rust + Tauri v2 + SQLite architecture with Event 100 phase waterfall, Cold vs. Fast Startup separation, tiered startup manager, Change Baselines, and 7-tool read-only stdio MCP server.',
      ],
      'zh-CN': [
        '基于 Rust + Tauri v2 + SQLite 的 v3 全新架构：完整 Event 100 瀑布图、冷启动/快速启动区分、分层启动项管理、变更基线对比以及 7 工具只读 stdio MCP 服务。',
      ],
    },
  },
];

export type ReleaseNoteBlock =
  | { kind: 'heading'; text: string }
  | { kind: 'bullet'; text: string }
  | { kind: 'paragraph'; text: string };

/**
 * Safely parses markdown-like GitHub Release notes into structured blocks without HTML injection.
 */
export function parseReleaseNotes(markdown: string): ReleaseNoteBlock[] {
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');
  const blocks: ReleaseNoteBlock[] = [];

  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (!line || line === '---' || line === '***') continue;
    if (line.startsWith('<!--') && line.endsWith('-->')) continue;

    const headingMatch = line.match(/^#{1,6}\s+(.*)$/);
    if (headingMatch) {
      const text = headingMatch[1].trim();
      if (text) blocks.push({ kind: 'heading', text });
      continue;
    }

    const bulletMatch = line.match(/^[-*+]\s+(.*)$/);
    if (bulletMatch) {
      const text = bulletMatch[1].trim();
      if (text) blocks.push({ kind: 'bullet', text });
      continue;
    }

    blocks.push({ kind: 'paragraph', text: line });
  }

  return blocks;
}

export type ReleaseNoteGroupKind = 'feature' | 'improvement' | 'fix' | 'other';

export interface ReleaseNoteCardItem {
  title: string | null;
  body: string;
}

export interface ReleaseNoteGroup {
  kind: ReleaseNoteGroupKind;
  title: string;
  items: ReleaseNoteCardItem[];
}

export interface StructuredReleaseNotes {
  intro: string[];
  groups: ReleaseNoteGroup[];
}

function classifyReleaseNoteGroup(title: string): ReleaseNoteGroupKind {
  const lower = title.trim().toLowerCase();
  if (
    lower.includes('added') ||
    lower.includes('feature') ||
    lower.includes('highlight') ||
    lower.includes('new') ||
    lower.includes('新功能') ||
    lower.includes('新增') ||
    lower.includes('亮点') ||
    lower.includes('更新亮点')
  ) {
    return 'feature';
  }
  if (
    lower.includes('fix') ||
    lower.includes('bug') ||
    lower.includes('修复') ||
    lower.includes('问题')
  ) {
    return 'fix';
  }
  if (
    lower.includes('changed') ||
    lower.includes('improv') ||
    lower.includes('perf') ||
    lower.includes('refactor') ||
    lower.includes('优化') ||
    lower.includes('改进') ||
    lower.includes('变更') ||
    lower.includes('性能')
  ) {
    return 'improvement';
  }
  return 'other';
}

function splitNoteCardItem(text: string): ReleaseNoteCardItem {
  const trimmed = text.trim();
  if (trimmed.startsWith('**')) {
    const closeIdx = trimmed.indexOf('**', 2);
    if (closeIdx > 2) {
      const title = trimmed.slice(2, closeIdx).trim();
      const after = trimmed.slice(closeIdx + 2);
      if (after.startsWith(':') || after.startsWith('：')) {
        return {
          title: title || null,
          body: after.slice(1).trim(),
        };
      }
    }
  }
  return { title: null, body: trimmed };
}

/**
 * Parses markdown release notes into Argus-style intro paragraphs and grouped feature cards.
 */
export function parseStructuredReleaseNotes(
  markdown: string,
  defaultGroupTitle = 'Highlights',
): StructuredReleaseNotes {
  const blocks = parseReleaseNotes(markdown);
  const intro: string[] = [];
  const groups: ReleaseNoteGroup[] = [];

  for (const block of blocks) {
    if (block.kind === 'heading') {
      groups.push({
        kind: classifyReleaseNoteGroup(block.text),
        title: block.text,
        items: [],
      });
      continue;
    }

    if (block.kind === 'bullet') {
      if (groups.length === 0) {
        groups.push({
          kind: classifyReleaseNoteGroup(defaultGroupTitle),
          title: defaultGroupTitle,
          items: [],
        });
      }
      groups[groups.length - 1].items.push(splitNoteCardItem(block.text));
      continue;
    }

    if (groups.length === 0) {
      intro.push(block.text);
    } else {
      groups[groups.length - 1].items.push({ title: null, body: block.text });
    }
  }

  return {
    intro,
    groups: groups.filter((group) => group.items.length > 0),
  };
}

export type InlineSegment =
  | { kind: 'text'; text: string }
  | { kind: 'bold'; text: string }
  | { kind: 'code'; text: string };

/**
 * Parses `**bold**` and `` `code` `` inline markers safely into React-renderable segments.
 */
export function parseInlineMarkdown(text: string): InlineSegment[] {
  const segments: InlineSegment[] = [];
  const pattern = /(\*\*[^*]+\*\*|`[^`]+`)/g;
  let lastIndex = 0;

  for (const match of text.matchAll(pattern)) {
    const index = match.index ?? 0;
    if (index > lastIndex) {
      segments.push({ kind: 'text', text: text.slice(lastIndex, index) });
    }
    const token = match[0];
    if (token.startsWith('**') && token.endsWith('**')) {
      segments.push({ kind: 'bold', text: token.slice(2, -2) });
    } else if (token.startsWith('`') && token.endsWith('`')) {
      segments.push({ kind: 'code', text: token.slice(1, -1) });
    }
    lastIndex = index + token.length;
  }

  if (lastIndex < text.length) {
    segments.push({ kind: 'text', text: text.slice(lastIndex) });
  }
  return segments;
}

/**
 * Selects pre-localized GitHub Release notes populated by Rust `boottime-core`, walking the
 * locale's fallback chain and falling back to `release.body`.
 */
export function getLocalizedReleaseNotes(release: ReleaseInfo, lang: Lang): string {
  const map = release.localized_notes;
  if (map) {
    for (const candidate of getLocaleMeta(lang).fallbackChain) {
      const notes = map[candidate]?.trim();
      if (notes) return notes;
    }
  }
  return release.body.trim();
}
