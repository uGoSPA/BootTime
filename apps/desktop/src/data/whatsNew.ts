import type { Lang } from '../i18n';

export interface WhatsNewRelease {
  version: string;
  date: string;
  highlights: Record<Lang, string[]>;
}

export const WHATS_NEW_RELEASES: WhatsNewRelease[] = [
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
