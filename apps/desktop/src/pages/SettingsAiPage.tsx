import { useState } from 'react';
import {
  ArrowRight,
  Check,
  Copy,
  Database,
  Download,
  Lock,
  ShieldCheck,
  Sparkles,
} from 'lucide-react';
import { t, type Lang } from '../i18n';
import type {
  BootOverviewDto,
  ChangeBaseline,
  McpConfigDto,
} from '../types/boottime';
import { formatDateTime } from '../utils/format';
import type { ThemePreference } from '../utils/theme';

interface SettingsAiPageProps {
  overview: BootOverviewDto;
  mcpConfig: McpConfigDto | null;
  baselines: ChangeBaseline[];
  lang: Lang;
  onLangChange: (lang: Lang) => void;
  theme: ThemePreference;
  onThemeChange: (theme: ThemePreference) => void;
  aclBusy: boolean;
  onGrantAcl: () => void;
  onRestoreAcl: () => void;
  onExportJson: () => void;
  onCopyText: (text: string) => Promise<void>;
  onJumpToBaselineCompare: (baselineId: string) => void;
}

const PRIVACY_EXAMPLES: Array<{ before: string; after: string }> = [
  {
    before: 'C:\\Users\\alice\\AppData\\Local\\Discord\\Update.exe --token=abc',
    after: '%LOCALAPPDATA%\\Discord\\Update.exe <args redacted>',
  },
  {
    before: 'C:\\Users\\alice\\Scripts\\startup.ahk',
    after: '%USERPROFILE%\\Scripts\\startup.ahk',
  },
  {
    before: 'D:\\Users\\bob\\Tools\\helper.exe',
    after: 'D:\\Users\\<user>\\Tools\\helper.exe',
  },
  {
    before: '\\\\fileserver01\\share\\agent.exe',
    after: '\\\\<host>\\share\\agent.exe',
  },
];

export function SettingsAiPage({
  overview,
  mcpConfig,
  baselines,
  lang,
  onLangChange,
  theme,
  onThemeChange,
  aclBusy,
  onGrantAcl,
  onRestoreAcl,
  onExportJson,
  onCopyText,
  onJumpToBaselineCompare,
}: SettingsAiPageProps) {
  const [copiedField, setCopiedField] = useState<'prompt' | 'json' | null>(null);

  const handleCopy = async (field: 'prompt' | 'json', text: string) => {
    await onCopyText(text);
    setCopiedField(field);
    window.setTimeout(() => setCopiedField(null), 1800);
  };

  return (
    <div className="space-y-5">
      <header>
        <h1 className="text-[24px] leading-tight font-semibold tracking-tight text-[var(--win-ink)]">
          {t(lang, 'settingsTitle')}
        </h1>
        <p className="mt-1 text-[13px] text-[var(--win-ink-2)]">{t(lang, 'settingsSubtitle')}</p>
      </header>

      {/* Top Grid: Preferences + ACL */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        {/* Language & Appearance */}
        <section className="win-card p-5">
          <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
            {t(lang, 'prefCardTitle')}
          </h2>
          <div className="mt-4 space-y-4">
            <div>
              <span className="mb-1.5 block text-[11.5px] font-medium text-[var(--win-ink-2)]">
                {t(lang, 'prefLanguage')}
              </span>
              <div className="win-segmented inline-flex text-[12px]">
                {(
                  [
                    ['zh-CN', t(lang, 'langZh')],
                    ['en-US', t(lang, 'langEn')],
                  ] as const
                ).map(([code, label]) => (
                  <button
                    key={code}
                    type="button"
                    onClick={() => onLangChange(code)}
                    className={`rounded-[4px] px-3.5 py-1.5 font-medium transition ${
                      lang === code
                        ? 'win-segmented-active'
                        : 'text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <span className="mb-1.5 block text-[11.5px] font-medium text-[var(--win-ink-2)]">
                {t(lang, 'prefTheme')}
              </span>
              <div className="win-segmented inline-flex text-[12px]">
                {(
                  [
                    ['system', t(lang, 'themeSystem')],
                    ['light', t(lang, 'themeLight')],
                    ['dark', t(lang, 'themeDark')],
                  ] as const
                ).map(([value, label]) => (
                  <button
                    key={value}
                    type="button"
                    onClick={() => onThemeChange(value)}
                    className={`rounded-[4px] px-3.5 py-1.5 font-medium transition ${
                      theme === value
                        ? 'win-segmented-active'
                        : 'text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          </div>
        </section>

        {/* Event Log ACL Card */}
        <section className="win-card p-5">
          <div className="flex items-start gap-2.5">
            <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-accent)]" />
            <div>
              <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'aclCardTitle')}
              </h2>
              <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                {t(lang, 'aclCardDesc')}
              </p>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap gap-2.5 text-[12px]">
            <div className="win-card-subtle px-3 py-2">
              <div className="text-[10.5px] text-[var(--win-ink-2)]">
                {t(lang, 'aclStatusLabel')}
              </div>
              <div
                className={`mt-0.5 font-semibold ${
                  overview.acl.state === 'granted'
                    ? 'text-[var(--win-success)]'
                    : 'text-[var(--win-warning)]'
                }`}
              >
                {overview.acl.state === 'granted'
                  ? t(lang, 'aclGranted')
                  : overview.acl.state === 'not_granted'
                    ? t(lang, 'aclNotGranted')
                    : t(lang, 'aclUnknown')}
              </div>
            </div>

            <div className="win-card-subtle px-3 py-2">
              <div className="text-[10.5px] text-[var(--win-ink-2)]">
                {t(lang, 'aclBackupLabel')}
              </div>
              <div className="mt-0.5 font-medium text-[var(--win-ink)]">
                {overview.acl.backup_exists ? t(lang, 'aclBackupYes') : t(lang, 'aclBackupNo')}
              </div>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap gap-2">
            <button
              type="button"
              onClick={onGrantAcl}
              disabled={aclBusy || overview.acl.state === 'granted'}
              className="win-btn-accent px-3.5 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
            >
              {aclBusy ? t(lang, 'aclGranting') : t(lang, 'aclGrantBtn')}
            </button>
            <button
              type="button"
              onClick={onRestoreAcl}
              disabled={aclBusy || !overview.acl.backup_exists}
              className="win-control px-3.5 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
            >
              {aclBusy ? t(lang, 'aclRestoring') : t(lang, 'aclRestoreBtn')}
            </button>
          </div>
        </section>
      </div>

      {/* History Database Card */}
      <section className="win-card p-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-2.5">
            <Database className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-accent)]" />
            <div>
              <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'dbCardTitle')}
              </h2>
              <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">{t(lang, 'dbCardDesc')}</p>
            </div>
          </div>
          <button
            type="button"
            onClick={onExportJson}
            className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium"
          >
            <Download className="h-3.5 w-3.5" />
            {t(lang, 'dbExportBtn')}
          </button>
        </div>

        <div className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <StatBox label={t(lang, 'dbBootsLabel')} value={String(overview.stats.boot_count)} />
          <StatBox
            label={t(lang, 'dbSnapshotsLabel')}
            value={String(overview.stats.snapshot_count)}
          />
          <StatBox
            label={t(lang, 'dbBaselinesLabel')}
            value={String(overview.stats.baseline_count)}
          />
          <StatBox
            label={t(lang, 'dbRangeLabel')}
            value={
              overview.stats.oldest_boot_utc && overview.stats.newest_boot_utc
                ? `${overview.stats.oldest_boot_utc.slice(5, 10)} → ${overview.stats.newest_boot_utc.slice(5, 10)}`
                : '—'
            }
          />
        </div>

        <div className="win-card-subtle mt-3 px-3 py-2 text-[12px]">
          <span className="text-[var(--win-ink-2)]">{t(lang, 'dbPathLabel')}: </span>
          <code className="break-all font-mono text-[11px] text-[var(--win-ink)]">
            {overview.db_path}
          </code>
        </div>

        <div className="mt-3 flex items-start gap-2 rounded-md border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-3.5 py-2.5 text-[12px] text-[var(--win-ink)]">
          <Lock className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-success)]" />
          <div>
            <span className="font-semibold">{t(lang, 'dbUninstallNoteTitle')}: </span>
            <span className="text-[var(--win-ink-2)]">{t(lang, 'dbUninstallNoteBody')}</span>
          </div>
        </div>
      </section>

      {/* Argus-style AI Access (MCP) Settings Card (neutral Fluent surface, no purple gradient) */}
      <section className="win-card p-5">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <Sparkles className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-accent)]" />
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                  {t(lang, 'aiCardTitle')}
                </h2>
                <span className="rounded-[4px] border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-success)]">
                  {t(lang, 'aiCardBadge')}
                </span>
              </div>
              <p className="mt-1 max-w-2xl text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                {t(lang, 'aiCardDesc')}
              </p>
            </div>
          </div>

          {mcpConfig && (
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => handleCopy('prompt', mcpConfig.ai_prompt)}
                className="win-btn-accent inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium"
              >
                {copiedField === 'prompt' ? (
                  <Check className="h-3.5 w-3.5" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                {t(lang, 'aiCopyPromptBtn')}
              </button>
              <button
                type="button"
                onClick={() => handleCopy('json', mcpConfig.json_config)}
                className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium"
              >
                {copiedField === 'json' ? (
                  <Check className="h-3.5 w-3.5" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                {t(lang, 'aiCopyJsonBtn')}
              </button>
            </div>
          )}
        </div>

        {/* Exact 7 Read-Only Tool Chips */}
        {mcpConfig && (
          <div className="mt-4">
            <div className="mb-2 text-[11.5px] font-medium text-[var(--win-ink-2)]">
              {t(lang, 'aiToolsLabel')} ({mcpConfig.tools.length})
            </div>
            <div className="flex flex-wrap gap-1.5">
              {mcpConfig.tools.map((tool) => (
                <code
                  key={tool}
                  className="rounded-[4px] border border-[var(--win-stroke-strong)] bg-[var(--win-layer-subtle)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--win-ink)]"
                >
                  {tool}
                </code>
              ))}
            </div>
          </div>
        )}

        {/* JSON Config Preview */}
        {mcpConfig && (
          <div className="mt-4">
            <div className="mb-1.5 text-[11.5px] font-medium text-[var(--win-ink-2)]">
              {t(lang, 'aiJsonLabel')}
            </div>
            <pre className="overflow-x-auto rounded-md border border-[var(--win-stroke-strong)] bg-[var(--win-code-bg)] p-3.5 font-mono text-[11.5px] leading-relaxed text-[var(--win-code-ink)]">
              {mcpConfig.json_config}
            </pre>
          </div>
        )}

        {/* Privacy Normalization Preview */}
        <div className="mt-5 border-t border-[var(--win-stroke)] pt-4">
          <div className="text-[12.5px] font-semibold text-[var(--win-ink)]">
            {t(lang, 'aiPrivacyTitle')}
          </div>
          <p className="mt-0.5 text-[11.5px] text-[var(--win-ink-2)]">
            {t(lang, 'aiPrivacySubtitle')}
          </p>
          <div className="mt-2.5 overflow-x-auto rounded-md border border-[var(--win-stroke)]">
            <table className="w-full text-left text-[11.5px]">
              <thead className="win-table-head">
                <tr>
                  <th className="px-3 py-2 font-medium">{t(lang, 'aiPrivacyBefore')}</th>
                  <th className="px-3 py-2 font-medium">{t(lang, 'aiPrivacyAfter')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--win-stroke)] font-mono">
                {PRIVACY_EXAMPLES.map((ex, i) => (
                  <tr key={i} className="win-row-hover">
                    <td className="px-3 py-2 text-[var(--win-ink-2)]">{ex.before}</td>
                    <td className="px-3 py-2 text-[var(--win-success)]">{ex.after}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* Change History Table */}
      <section className="win-card overflow-hidden">
        <div className="border-b border-[var(--win-stroke)] px-5 py-3.5">
          <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
            {t(lang, 'changeHistoryTitle')}
          </h2>
          <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
            {t(lang, 'changeHistorySubtitle')}
          </p>
        </div>

        {baselines.length === 0 ? (
          <div className="px-5 py-6 text-center text-[12px] text-[var(--win-ink-2)]">
            {t(lang, 'baselinesEmpty')}
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-[12px]">
              <thead className="win-table-head font-medium">
                <tr>
                  <th className="whitespace-nowrap px-5 py-2.5">{t(lang, 'colChangedAt')}</th>
                  <th className="whitespace-nowrap px-3 py-2.5">{t(lang, 'colItem')}</th>
                  <th className="whitespace-nowrap px-3 py-2.5">{t(lang, 'colTransition')}</th>
                  <th className="whitespace-nowrap px-3 py-2.5">{t(lang, 'colNote')}</th>
                  <th className="px-5 py-2.5 text-right" />
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--win-stroke)]">
                {baselines.map((bl) => (
                  <tr key={bl.id} className="win-row-hover">
                    <td className="whitespace-nowrap px-5 py-2.5 tabular-nums text-[var(--win-ink-2)]">
                      {formatDateTime(bl.changed_at_utc, lang)}
                    </td>
                    <td className="px-3 py-2.5 font-medium text-[var(--win-ink)]">
                      {bl.startup_item_name}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2.5 text-[var(--win-ink-2)]">
                      {bl.previous_state} → {bl.new_state}
                    </td>
                    <td className="px-3 py-2.5 text-[var(--win-ink-2)]">{bl.note ?? '—'}</td>
                    <td className="px-5 py-2.5 text-right">
                      <button
                        type="button"
                        onClick={() => onJumpToBaselineCompare(bl.id)}
                        className="win-control inline-flex items-center gap-1 whitespace-nowrap px-2.5 py-1 text-[11.5px] font-medium text-[var(--win-accent)]"
                      >
                        {t(lang, 'baselineCompareBtn')}
                        <ArrowRight className="h-3 w-3" />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

function StatBox({ label, value }: { label: string; value: string }) {
  return (
    <div className="win-card-subtle px-3.5 py-2.5">
      <div className="text-[11px] text-[var(--win-ink-2)]">{label}</div>
      <div className="mt-1 text-[16px] font-semibold tabular-nums text-[var(--win-ink)]">
        {value}
      </div>
    </div>
  );
}
