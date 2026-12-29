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
    <div className="space-y-6">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight text-slate-900 dark:text-white">
          {t(lang, 'settingsTitle')}
        </h1>
        <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
          {t(lang, 'settingsSubtitle')}
        </p>
      </header>

      {/* Top Grid: Preferences + ACL */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        {/* Language & Appearance */}
        <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
          <h2 className="text-base font-semibold text-slate-900 dark:text-white">
            {t(lang, 'prefCardTitle')}
          </h2>
          <div className="mt-4 space-y-4">
            <div>
              <span className="mb-1.5 block text-xs font-medium text-slate-500 dark:text-slate-400">
                {t(lang, 'prefLanguage')}
              </span>
              <div className="inline-flex rounded-lg border border-slate-200 bg-slate-50 p-0.5 text-xs dark:border-slate-700 dark:bg-slate-800">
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
                    className={`rounded-md px-3.5 py-1.5 font-medium transition ${
                      lang === code
                        ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-700 dark:text-white'
                        : 'text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-100'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <span className="mb-1.5 block text-xs font-medium text-slate-500 dark:text-slate-400">
                {t(lang, 'prefTheme')}
              </span>
              <div className="inline-flex rounded-lg border border-slate-200 bg-slate-50 p-0.5 text-xs dark:border-slate-700 dark:bg-slate-800">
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
                    className={`rounded-md px-3.5 py-1.5 font-medium transition ${
                      theme === value
                        ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-700 dark:text-white'
                        : 'text-slate-500 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-100'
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
        <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
          <div className="flex items-start gap-2.5">
            <ShieldCheck className="mt-0.5 h-5 w-5 shrink-0 text-teal-600 dark:text-teal-400" />
            <div>
              <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                {t(lang, 'aclCardTitle')}
              </h2>
              <p className="mt-1 text-xs leading-relaxed text-slate-500 dark:text-slate-400">
                {t(lang, 'aclCardDesc')}
              </p>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap gap-3 text-xs">
            <div className="rounded-lg border border-slate-200/80 bg-slate-50 px-3 py-2 dark:border-slate-700 dark:bg-slate-800/60">
              <div className="text-[10px] text-slate-500 dark:text-slate-400">
                {t(lang, 'aclStatusLabel')}
              </div>
              <div
                className={`mt-0.5 font-semibold ${
                  overview.acl.state === 'granted'
                    ? 'text-emerald-600 dark:text-emerald-400'
                    : 'text-amber-600 dark:text-amber-400'
                }`}
              >
                {overview.acl.state === 'granted'
                  ? t(lang, 'aclGranted')
                  : overview.acl.state === 'not_granted'
                    ? t(lang, 'aclNotGranted')
                    : t(lang, 'aclUnknown')}
              </div>
            </div>

            <div className="rounded-lg border border-slate-200/80 bg-slate-50 px-3 py-2 dark:border-slate-700 dark:bg-slate-800/60">
              <div className="text-[10px] text-slate-500 dark:text-slate-400">
                {t(lang, 'aclBackupLabel')}
              </div>
              <div className="mt-0.5 font-medium text-slate-800 dark:text-slate-200">
                {overview.acl.backup_exists ? t(lang, 'aclBackupYes') : t(lang, 'aclBackupNo')}
              </div>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap gap-2">
            <button
              type="button"
              onClick={onGrantAcl}
              disabled={aclBusy || overview.acl.state === 'granted'}
              className="rounded-lg bg-teal-600 px-3.5 py-2 text-xs font-semibold text-white transition hover:bg-teal-700 disabled:cursor-not-allowed disabled:opacity-50"
            >
              {aclBusy ? t(lang, 'aclGranting') : t(lang, 'aclGrantBtn')}
            </button>
            <button
              type="button"
              onClick={onRestoreAcl}
              disabled={aclBusy || !overview.acl.backup_exists}
              className="rounded-lg border border-slate-200 bg-white px-3.5 py-2 text-xs font-medium text-slate-700 transition hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            >
              {aclBusy ? t(lang, 'aclRestoring') : t(lang, 'aclRestoreBtn')}
            </button>
          </div>
        </section>
      </div>

      {/* History Database Card */}
      <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-2.5">
            <Database className="mt-0.5 h-5 w-5 shrink-0 text-sky-600 dark:text-sky-400" />
            <div>
              <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                {t(lang, 'dbCardTitle')}
              </h2>
              <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                {t(lang, 'dbCardDesc')}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onExportJson}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-800 shadow-2xs transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:hover:bg-slate-700"
          >
            <Download className="h-3.5 w-3.5" />
            {t(lang, 'dbExportBtn')}
          </button>
        </div>

        <div className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <StatBox label={t(lang, 'dbBootsLabel')} value={String(overview.stats.boot_count)} />
          <StatBox label={t(lang, 'dbSnapshotsLabel')} value={String(overview.stats.snapshot_count)} />
          <StatBox label={t(lang, 'dbBaselinesLabel')} value={String(overview.stats.baseline_count)} />
          <StatBox
            label={t(lang, 'dbRangeLabel')}
            value={
              overview.stats.oldest_boot_utc && overview.stats.newest_boot_utc
                ? `${overview.stats.oldest_boot_utc.slice(5, 10)} → ${overview.stats.newest_boot_utc.slice(5, 10)}`
                : '—'
            }
          />
        </div>

        <div className="mt-3 rounded-lg border border-slate-200/80 bg-slate-50/70 px-3 py-2 text-xs dark:border-slate-800 dark:bg-slate-800/40">
          <span className="text-slate-500 dark:text-slate-400">{t(lang, 'dbPathLabel')}: </span>
          <code className="break-all font-mono text-[11px] text-slate-800 dark:text-slate-200">
            {overview.db_path}
          </code>
        </div>

        <div className="mt-3 flex items-start gap-2 rounded-xl border border-emerald-200/80 bg-emerald-50/70 px-3.5 py-2.5 text-xs text-emerald-900 dark:border-emerald-800/60 dark:bg-emerald-950/35 dark:text-emerald-200">
          <Lock className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-600 dark:text-emerald-400" />
          <div>
            <span className="font-semibold">{t(lang, 'dbUninstallNoteTitle')}: </span>
            {t(lang, 'dbUninstallNoteBody')}
          </div>
        </div>
      </section>

      {/* Argus-style AI Access (MCP) Card */}
      <section className="rounded-2xl border border-indigo-200/80 bg-gradient-to-br from-white to-indigo-50/40 p-5 shadow-xs dark:border-indigo-900/70 dark:from-slate-900/90 dark:to-indigo-950/25">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-indigo-100 text-indigo-700 dark:bg-indigo-900/60 dark:text-indigo-300">
              <Sparkles className="h-5 w-5" />
            </div>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                  {t(lang, 'aiCardTitle')}
                </h2>
                <span className="rounded-full border border-emerald-200 bg-emerald-50 px-2 py-0.5 text-[11px] font-semibold text-emerald-700 dark:border-emerald-800/60 dark:bg-emerald-950/50 dark:text-emerald-300">
                  {t(lang, 'aiCardBadge')}
                </span>
              </div>
              <p className="mt-1 max-w-2xl text-xs leading-relaxed text-slate-600 dark:text-slate-300">
                {t(lang, 'aiCardDesc')}
              </p>
            </div>
          </div>

          {mcpConfig && (
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => handleCopy('prompt', mcpConfig.ai_prompt)}
                className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-2 text-xs font-semibold text-white shadow-xs transition hover:bg-indigo-700"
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
                className="inline-flex items-center gap-1.5 rounded-lg border border-indigo-200 bg-white px-3.5 py-2 text-xs font-semibold text-indigo-700 transition hover:bg-indigo-50 dark:border-indigo-700 dark:bg-slate-800 dark:text-indigo-200 dark:hover:bg-slate-700"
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

        {/* Exact 7 Read-Only Tool Badges */}
        {mcpConfig && (
          <div className="mt-4">
            <div className="mb-2 text-xs font-semibold text-slate-700 dark:text-slate-300">
              {t(lang, 'aiToolsLabel')} ({mcpConfig.tools.length})
            </div>
            <div className="flex flex-wrap gap-1.5">
              {mcpConfig.tools.map((tool) => (
                <code
                  key={tool}
                  className="rounded-md border border-indigo-200/80 bg-white px-2.5 py-1 font-mono text-[11px] font-medium text-indigo-800 dark:border-indigo-800/70 dark:bg-slate-900 dark:text-indigo-300"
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
            <div className="mb-1.5 text-xs font-semibold text-slate-700 dark:text-slate-300">
              {t(lang, 'aiJsonLabel')}
            </div>
            <pre className="overflow-x-auto rounded-xl border border-slate-200 bg-slate-950 p-3.5 font-mono text-[11px] leading-relaxed text-slate-100 dark:border-slate-700">
              {mcpConfig.json_config}
            </pre>
          </div>
        )}

        {/* Privacy Normalization Preview */}
        <div className="mt-5 border-t border-indigo-100 pt-4 dark:border-indigo-900/50">
          <div className="text-xs font-semibold text-slate-800 dark:text-slate-200">
            {t(lang, 'aiPrivacyTitle')}
          </div>
          <p className="mt-0.5 text-[11px] text-slate-500 dark:text-slate-400">
            {t(lang, 'aiPrivacySubtitle')}
          </p>
          <div className="mt-2.5 overflow-x-auto rounded-xl border border-slate-200/80 bg-white dark:border-slate-800 dark:bg-slate-900/75">
            <table className="w-full text-left text-[11px]">
              <thead className="border-b border-slate-100 bg-slate-50/70 text-slate-500 dark:border-slate-800 dark:bg-slate-800/50 dark:text-slate-400">
                <tr>
                  <th className="px-3 py-2 font-medium">{t(lang, 'aiPrivacyBefore')}</th>
                  <th className="px-3 py-2 font-medium">{t(lang, 'aiPrivacyAfter')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 font-mono dark:divide-slate-800/70">
                {PRIVACY_EXAMPLES.map((ex, i) => (
                  <tr key={i}>
                    <td className="px-3 py-2 text-slate-500 dark:text-slate-400">{ex.before}</td>
                    <td className="px-3 py-2 text-emerald-700 dark:text-emerald-400">{ex.after}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* Change History Table */}
      <section className="rounded-2xl border border-slate-200/80 bg-white shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
        <div className="border-b border-slate-100 px-5 py-4 dark:border-slate-800">
          <h2 className="text-base font-semibold text-slate-900 dark:text-white">
            {t(lang, 'changeHistoryTitle')}
          </h2>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            {t(lang, 'changeHistorySubtitle')}
          </p>
        </div>

        {baselines.length === 0 ? (
          <div className="px-5 py-6 text-center text-xs text-slate-500 dark:text-slate-400">
            {t(lang, 'baselinesEmpty')}
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead className="bg-slate-50/80 font-medium text-slate-500 dark:bg-slate-800/50 dark:text-slate-400">
                <tr>
                  <th className="px-5 py-2.5">{t(lang, 'colChangedAt')}</th>
                  <th className="px-3 py-2.5">{t(lang, 'colItem')}</th>
                  <th className="px-3 py-2.5">{t(lang, 'colTransition')}</th>
                  <th className="px-3 py-2.5">{t(lang, 'colNote')}</th>
                  <th className="px-5 py-2.5 text-right" />
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-slate-800/80">
                {baselines.map((bl) => (
                  <tr key={bl.id} className="hover:bg-slate-50/60 dark:hover:bg-slate-800/40">
                    <td className="px-5 py-2.5 tabular-nums text-slate-500 dark:text-slate-400">
                      {formatDateTime(bl.changed_at_utc, lang)}
                    </td>
                    <td className="px-3 py-2.5 font-semibold text-slate-900 dark:text-slate-100">
                      {bl.startup_item_name}
                    </td>
                    <td className="px-3 py-2.5 text-slate-600 dark:text-slate-300">
                      {bl.previous_state} → {bl.new_state}
                    </td>
                    <td className="px-3 py-2.5 text-slate-500 dark:text-slate-400">
                      {bl.note ?? '—'}
                    </td>
                    <td className="px-5 py-2.5 text-right">
                      <button
                        type="button"
                        onClick={() => onJumpToBaselineCompare(bl.id)}
                        className="inline-flex items-center gap-1 rounded-full border border-amber-200 bg-amber-50 px-2.5 py-0.5 font-medium text-amber-800 transition hover:bg-amber-100 dark:border-amber-800/70 dark:bg-amber-950/50 dark:text-amber-300"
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
    <div className="rounded-xl border border-slate-200/80 bg-slate-50/70 px-3.5 py-2.5 dark:border-slate-800 dark:bg-slate-800/40">
      <div className="text-[11px] text-slate-500 dark:text-slate-400">{label}</div>
      <div className="mt-1 text-base font-semibold tabular-nums text-slate-900 dark:text-white">
        {value}
      </div>
    </div>
  );
}
