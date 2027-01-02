import { useRef, useState, type ChangeEvent, type ReactNode } from 'react';
import {
  AlertTriangle,
  ArrowRight,
  Bell,
  Check,
  Copy,
  CornerDownRight,
  Database,
  Download,
  ExternalLink,
  FileText,
  FolderOpen,
  Info,
  Loader2,
  Lock,
  Shield,
  ShieldCheck,
  ShieldOff,
  Sparkles,
  Upload,
  Wrench,
} from 'lucide-react';
import { CollapsibleSection } from '../components/ui/CollapsibleSection';
import { SegmentedControl } from '../components/ui/SegmentedControl';
import {
  MAX_HISTORY_IMPORT_BYTES,
  type LastImportRecord,
} from '../hooks/useBackgroundAndExport';
import { SUPPORTED_LOCALES, t, type Lang } from '../i18n';
import type {
  BackgroundSettings,
  BootOverviewDto,
  ChangeBaseline,
  ExportHistoryResultDto,
  McpConfigDto,
  SystemAppearance,
  UpdateSettings,
} from '../types/boottime';
import {
  ACCENT_PRESET_ORDER,
  ACCENT_PRESETS,
  DEFAULT_ACCENT,
  normalizeHexColor,
  type AccentPreference,
} from '../utils/accent';
import { formatBytes, formatDateTime } from '../utils/format';
import type { MotionPreference } from '../utils/motion';
import type { ThemePreference } from '../utils/theme';
import type { VisualEffectPreference } from '../utils/visualEffects';

export interface SettingsBackgroundSection {
  settings: BackgroundSettings | null;
  busy: boolean;
  onToggleStartupTask: (enabled: boolean) => void;
  onTogglePostBootNotify: (enabled: boolean) => void;
  onToggleHibernateNotify?: (enabled: boolean) => void;
  onSendTestNotification: () => void;
  onRepairIdentity: () => void;
  onToggleAlwaysRunAsAdmin?: (enabled: boolean) => void;
  onRelaunchAsAdmin?: () => void;
  onOpenWindowsSettings: (uri: string) => void;
}

export interface SettingsUpdatesSection {
  settings?: UpdateSettings | null;
  busy?: boolean;
  onToggleAutoCheck?: (enabled: boolean) => void;
  onToggleIncludePrereleases?: (enabled: boolean) => void;
  onClearSkippedVersion?: () => void;
}

export interface SettingsAppearanceSection {
  lang: Lang;
  onLangChange: (lang: Lang) => void;
  theme: ThemePreference;
  onThemeChange: (theme: ThemePreference) => void;
  motion?: MotionPreference;
  onMotionChange?: (motion: MotionPreference) => void;
  transparency?: VisualEffectPreference;
  onTransparencyChange?: (pref: VisualEffectPreference) => void;
  scrollbars?: VisualEffectPreference;
  onScrollbarsChange?: (pref: VisualEffectPreference) => void;
  accent?: AccentPreference;
  onAccentChange?: (accent: AccentPreference) => void;
  systemAppearance?: SystemAppearance | null;
}

export interface SettingsAclSection {
  busy: boolean;
  action?: 'grant' | 'revoke' | null;
  onGrant: () => void;
  onRestore: () => void;
}

export interface SettingsStorageSection {
  exportingHistory?: boolean;
  exportingLogs?: boolean;
  importingHistory?: boolean;
  lastHistoryExport?: Pick<ExportHistoryResultDto, 'path' | 'file_name' | 'bytes'> | null;
  lastLogExport?: Pick<ExportHistoryResultDto, 'path' | 'file_name' | 'bytes'> | null;
  lastImport?: LastImportRecord | null;
  onRevealExportedFile?: (path: string) => void;
  onExportJson: () => void;
  onExportLogs?: () => void;
  onPickHistoryImport?: () => void;
  onImportHistoryFile?: (fileName: string, rawJson: string, byteSize?: number) => void;
}

export interface SettingsAiPageProps {
  overview: BootOverviewDto;
  mcpConfig: McpConfigDto | null;
  baselines: ChangeBaseline[];
  background: SettingsBackgroundSection;
  updates?: SettingsUpdatesSection;
  appearance: SettingsAppearanceSection;
  acl: SettingsAclSection;
  storage: SettingsStorageSection;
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
  background,
  updates,
  appearance,
  acl,
  storage,
  onCopyText,
  onJumpToBaselineCompare,
}: SettingsAiPageProps) {
  const {
    settings: backgroundSettings,
    busy: bgBusy,
    onToggleStartupTask,
    onTogglePostBootNotify,
    onToggleHibernateNotify,
    onSendTestNotification,
    onRepairIdentity,
    onToggleAlwaysRunAsAdmin,
    onRelaunchAsAdmin,
    onOpenWindowsSettings,
  } = background;
  const {
    settings: updateSettings = null,
    busy: updateBusy = false,
    onToggleAutoCheck: onToggleAutoCheckUpdates,
    onToggleIncludePrereleases,
    onClearSkippedVersion,
  } = updates ?? {};
  const {
    lang,
    onLangChange,
    theme,
    onThemeChange,
    motion = 'system',
    onMotionChange,
    transparency = 'system',
    onTransparencyChange,
    scrollbars = 'system',
    onScrollbarsChange,
    accent = DEFAULT_ACCENT,
    onAccentChange,
    systemAppearance = null,
  } = appearance;
  const {
    busy: aclBusy,
    action: aclAction = null,
    onGrant: onGrantAcl,
    onRestore: onRestoreAcl,
  } = acl;
  const {
    exportingHistory = false,
    exportingLogs = false,
    importingHistory = false,
    lastHistoryExport = null,
    lastLogExport = null,
    lastImport = null,
    onRevealExportedFile,
    onExportJson,
    onExportLogs,
    onPickHistoryImport,
    onImportHistoryFile,
  } = storage;
  const [copiedField, setCopiedField] = useState<'prompt' | 'json' | null>(null);
  const importFileInputRef = useRef<HTMLInputElement | null>(null);

  const handleImportInputChange = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file || !onImportHistoryFile) return;
    if (file.size > MAX_HISTORY_IMPORT_BYTES) {
      onImportHistoryFile(file.name, '', file.size);
      return;
    }
    const rawJson = await file.text();
    onImportHistoryFile(file.name, rawJson, file.size);
  };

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

      {/* Language & Appearance (full-width balanced 2-column card, #21) */}
      <section className="win-card p-5" data-settings-card="appearance">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
            {t(lang, 'prefCardTitle')}
          </h2>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-6 lg:grid-cols-2">
          {/* Left column: Language, Theme, Accent Color */}
          <div className="space-y-4">
            <div>
              <span className="mb-1.5 block text-[11.5px] font-medium text-[var(--win-ink-2)]">
                {t(lang, 'prefLanguage')}
              </span>
              <SegmentedControl
                ariaLabel={t(lang, 'prefLanguage')}
                value={lang}
                onChange={onLangChange}
                options={SUPPORTED_LOCALES.map((meta) => ({
                  value: meta.id,
                  label: meta.nativeName,
                }))}
              />
            </div>

            <div>
              <span className="mb-1.5 block text-[11.5px] font-medium text-[var(--win-ink-2)]">
                {t(lang, 'prefTheme')}
              </span>
              <SegmentedControl
                ariaLabel={t(lang, 'prefTheme')}
                value={theme}
                onChange={onThemeChange}
                options={[
                  { value: 'system', label: t(lang, 'themeSystem') },
                  { value: 'light', label: t(lang, 'themeLight') },
                  { value: 'dark', label: t(lang, 'themeDark') },
                ]}
              />
            </div>

            <div>
              <div className="mb-1.5 flex items-center justify-between gap-2 text-[11.5px]">
                <span className="font-medium text-[var(--win-ink-2)]">
                  {t(lang, 'prefAccent')}
                </span>
                <span className="font-mono text-[11px] text-[var(--win-ink-3)]">
                  {accent === 'system' && systemAppearance?.supports_system_accent
                    ? `${t(lang, 'accentSystemWin11')}${
                        normalizeHexColor(systemAppearance.accent_hex)
                          ? ` · ${normalizeHexColor(systemAppearance.accent_hex)}`
                          : ''
                      }`
                    : t(
                        lang,
                        ACCENT_PRESETS[accent === 'system' ? 'blue' : accent].labelKey,
                      )}
                </span>
              </div>

              <div
                className="grid grid-cols-4 gap-1.5"
                role="group"
                aria-label={t(lang, 'prefAccent')}
              >
                {ACCENT_PRESET_ORDER.map((presetId) => {
                  const preset = ACCENT_PRESETS[presetId];
                  const active = accent === presetId;
                  return (
                    <button
                      key={presetId}
                      type="button"
                      aria-pressed={active}
                      onClick={() => onAccentChange?.(presetId)}
                      className={`flex items-center gap-2 rounded-[5px] border px-2.5 py-1.5 text-[12px] font-medium transition ${
                        active
                          ? 'border-[var(--win-accent)] bg-[var(--win-accent-subtle)] text-[var(--win-ink)]'
                          : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:bg-[var(--win-hover)] hover:text-[var(--win-ink)]'
                      }`}
                    >
                      <span
                        className="flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full border border-black/15"
                        style={{ backgroundColor: preset.swatchHex }}
                      >
                        {active && <Check className="h-2.5 w-2.5 text-white drop-shadow" strokeWidth={3} />}
                      </span>
                      <span className="truncate">{t(lang, preset.labelKey)}</span>
                    </button>
                  );
                })}
              </div>

              {systemAppearance?.supports_system_accent && (
                <div
                  className={`mt-2 flex items-center justify-between gap-2 rounded-[5px] border px-2.5 py-2 transition ${
                    accent === 'system'
                      ? 'border-[var(--win-accent)] bg-[var(--win-accent-subtle)]'
                      : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)]'
                  }`}
                >
                  <button
                    type="button"
                    aria-pressed={accent === 'system'}
                    onClick={() => onAccentChange?.('system')}
                    className="flex min-w-0 flex-1 items-center gap-2.5 rounded-[4px] py-0.5 text-left focus:outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--win-accent)]"
                  >
                    <span
                      className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border border-black/15"
                      style={{
                        backgroundColor:
                          normalizeHexColor(systemAppearance.accent_hex) ??
                          ACCENT_PRESETS.blue.swatchHex,
                      }}
                    >
                      {accent === 'system' && (
                        <Check className="h-2.5 w-2.5 text-white drop-shadow" strokeWidth={3} />
                      )}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center gap-1.5 text-[12px] font-medium text-[var(--win-ink)]">
                        <span className="truncate">{t(lang, 'accentSystemWin11')}</span>
                        {normalizeHexColor(systemAppearance.accent_hex) && (
                          <code className="rounded-[3px] bg-[var(--win-card)] px-1 py-0.5 font-mono text-[10px] text-[var(--win-ink-2)]">
                            {normalizeHexColor(systemAppearance.accent_hex)}
                          </code>
                        )}
                      </span>
                      <span className="block truncate text-[10.5px] text-[var(--win-ink-2)]">
                        {t(lang, 'accentSystemWin11Desc')}
                      </span>
                    </span>
                  </button>

                  <button
                    type="button"
                    onClick={() => onOpenWindowsSettings('ms-settings:colors')}
                    className="win-control inline-flex shrink-0 items-center gap-1 px-2 py-1 text-[11px] font-medium"
                  >
                    <span>{t(lang, 'accentOpenWinColors')}</span>
                    <ExternalLink className="h-3 w-3" />
                  </button>
                </div>
              )}
            </div>
          </div>

          {/* Right column: Windows 11 Accessibility > Visual Effects alignment (#21) */}
          <div className="space-y-4 border-t border-[var(--win-stroke)] pt-4 lg:border-t-0 lg:border-l lg:pt-0 lg:pl-6">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-[12.5px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'prefVisualEffectsHeading')}
              </span>
              <button
                type="button"
                onClick={() => onOpenWindowsSettings('ms-settings:easeofaccess-visualeffects')}
                className="win-control inline-flex shrink-0 items-center gap-1 px-2 py-1 text-[11px] font-medium"
              >
                <span>{t(lang, 'prefOpenVisualEffects')}</span>
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>

            <div>
              <span className="mb-1.5 block text-[11.5px] font-medium text-[var(--win-ink-2)]">
                {t(lang, 'prefMotion')}
              </span>
              <SegmentedControl
                ariaLabel={t(lang, 'prefMotion')}
                value={motion}
                onChange={(next) => onMotionChange?.(next)}
                options={[
                  { value: 'system', label: t(lang, 'motionSystem') },
                  { value: 'on', label: t(lang, 'motionOn') },
                  { value: 'off', label: t(lang, 'motionOff') },
                ]}
              />
              <p className="mt-1.5 text-[11px] leading-relaxed text-[var(--win-ink-3)]">
                {t(lang, 'prefMotionHint')}
              </p>
            </div>

            <div>
              <span className="mb-1.5 block text-[11.5px] font-medium text-[var(--win-ink-2)]">
                {t(lang, 'prefTransparency')}
              </span>
              <SegmentedControl
                ariaLabel={t(lang, 'prefTransparency')}
                value={transparency}
                onChange={(next) => onTransparencyChange?.(next)}
                options={[
                  { value: 'system', label: t(lang, 'motionSystem') },
                  { value: 'on', label: t(lang, 'motionOn') },
                  { value: 'off', label: t(lang, 'motionOff') },
                ]}
              />
              <p className="mt-1.5 text-[11px] leading-relaxed text-[var(--win-ink-3)]">
                {t(lang, 'prefTransparencyHint')}
              </p>
              <CollapsibleSection
                open={transparency === 'on' && systemAppearance?.transparency_enabled === false}
              >
                <div
                  role="note"
                  data-transparency-system-off="true"
                  className="mt-2 flex items-start gap-2 rounded-md border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-2.5 py-2 text-[11px] leading-relaxed text-[var(--win-ink)]"
                >
                  <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-warning)]" />
                  <span>
                    {t(lang, 'prefTransparencySystemOffNote')}{' '}
                    <button
                      type="button"
                      onClick={() => onOpenWindowsSettings('ms-settings:easeofaccess-visualeffects')}
                      className="font-medium text-[var(--win-accent)] hover:underline"
                    >
                      {t(lang, 'prefOpenVisualEffects')}
                    </button>
                  </span>
                </div>
              </CollapsibleSection>
            </div>

            <div>
              <span className="mb-1.5 block text-[11.5px] font-medium text-[var(--win-ink-2)]">
                {t(lang, 'prefScrollbars')}
              </span>
              <SegmentedControl
                ariaLabel={t(lang, 'prefScrollbars')}
                value={scrollbars}
                onChange={(next) => onScrollbarsChange?.(next)}
                options={[
                  { value: 'system', label: t(lang, 'motionSystem') },
                  { value: 'on', label: t(lang, 'motionOn') },
                  { value: 'off', label: t(lang, 'motionOff') },
                ]}
              />
              <p className="mt-1.5 text-[11px] leading-relaxed text-[var(--win-ink-3)]">
                {t(lang, 'prefScrollbarsHint')}
              </p>
            </div>
          </div>
        </div>
      </section>

      {/* Event Log ACL Card (single state-aware button + unified header, #21, #28) */}
      <section className="win-card p-5" data-settings-card="acl">
        <SettingsCardHeader
          icon={<ShieldCheck className="h-4 w-4 text-[var(--win-accent)]" />}
          title={t(lang, 'aclCardTitle')}
          badge={
            <span
              className={`rounded-[4px] border px-2 py-0.5 text-[11px] font-medium ${
                overview.acl.state === 'granted'
                  ? 'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]'
                  : overview.acl.state === 'not_granted'
                    ? 'border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] text-[var(--win-warning)]'
                    : 'border-[var(--win-stroke-strong)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)]'
              }`}
            >
              {overview.acl.state === 'granted'
                ? t(lang, 'aclGranted')
                : overview.acl.state === 'not_granted'
                  ? t(lang, 'aclNotGranted')
                  : t(lang, 'aclUnknown')}
            </span>
          }
          description={t(lang, 'aclCardDesc')}
          actions={
            overview.acl.state === 'granted' ? (
              <button
                type="button"
                data-acl-action="revoke"
                data-icon-host="true"
                onClick={onRestoreAcl}
                disabled={aclBusy}
                className="inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap rounded-[5px] border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] px-3.5 py-1.5 text-[12px] font-medium text-[var(--win-danger)] transition hover:brightness-95 active:scale-[0.985] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-[var(--win-danger)] disabled:cursor-not-allowed disabled:opacity-45"
              >
                <ShieldOff data-icon-motion="shield-off" className="h-3.5 w-3.5 shrink-0" />
                <span>
                  {aclAction === 'revoke' || (aclBusy && aclAction === null)
                    ? t(lang, 'aclRestoring')
                    : t(lang, 'aclRestoreBtn')}
                </span>
              </button>
            ) : (
              <>
                <button
                  type="button"
                  data-acl-action="grant"
                  onClick={onGrantAcl}
                  disabled={aclBusy}
                  className="win-btn-accent inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap px-3.5 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
                >
                  <ShieldCheck className="h-3.5 w-3.5 shrink-0" />
                  <span>
                    {aclAction === 'grant' || (aclBusy && aclAction === null)
                      ? t(lang, 'aclGranting')
                      : t(lang, 'aclGrantBtn')}
                  </span>
                </button>
                {overview.acl.backup_exists && (
                  <button
                    type="button"
                    data-acl-action="restore-backup"
                    onClick={onRestoreAcl}
                    disabled={aclBusy}
                    className="win-control inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
                  >
                    <ShieldOff className="h-3.5 w-3.5 shrink-0" />
                    <span>
                      {aclAction === 'revoke' ? t(lang, 'aclRestoring') : t(lang, 'aclRestoreBackupBtn')}
                    </span>
                  </button>
                )}
              </>
            )
          }
        />

        <div className="win-card-subtle mt-4 flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-3.5 py-2.5 text-[12px]">
          <div className="flex items-center gap-2">
            {overview.acl.backup_exists ? (
              <Check className="h-3.5 w-3.5 shrink-0 text-[var(--win-success)]" />
            ) : (
              <Info className="h-3.5 w-3.5 shrink-0 text-[var(--win-ink-3)]" />
            )}
            <span className="text-[var(--win-ink-2)]">
              {t(lang, 'aclBackupLabel')}:{' '}
              <span className="font-medium text-[var(--win-ink)]">
                {overview.acl.backup_exists ? t(lang, 'aclBackupYes') : t(lang, 'aclBackupNo')}
              </span>
            </span>
          </div>

          {overview.acl.state === 'granted' && (
            <p className="text-[11.5px] leading-relaxed text-[var(--win-ink-2)]">
              {t(lang, 'aclRevokeHint')}
            </p>
          )}
        </div>
      </section>

      {/* Background Tasks & Post-Boot Notifications */}
      {backgroundSettings && (
        <section className="win-card p-5" aria-label={t(lang, 'bgCardTitle')}>
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="flex items-start gap-2.5">
              <Bell className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-accent)]" />
              <div>
                <div className="flex flex-wrap items-center gap-2">
                  <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                    {t(lang, 'bgCardTitle')}
                  </h2>
                  <span className="rounded-[4px] border border-[var(--win-stroke-strong)] bg-[var(--win-layer-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-ink-2)]">
                    {t(lang, 'bgCardBadge')}
                  </span>
                </div>
                <p className="mt-1 max-w-3xl text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                  {t(lang, 'bgCardSubtitle')}
                </p>
              </div>
            </div>
          </div>

          <div className="mt-4 space-y-0">
            {/* Parent Row: Post-boot startup check */}
            <div className="win-card-subtle p-4">
              <div className="flex items-start justify-between gap-4">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-[13px] font-semibold text-[var(--win-ink)]">
                      {t(lang, 'bgParentTitle')}
                    </span>
                    <span
                      className={`rounded-[4px] border px-2 py-0.5 text-[10.5px] font-medium ${
                        backgroundSettings.startup_registration === 'enabled'
                          ? 'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]'
                          : 'border-[var(--win-stroke-strong)] bg-[var(--win-card)] text-[var(--win-ink-2)]'
                      }`}
                    >
                      {backgroundSettings.startup_registration === 'enabled'
                        ? t(lang, 'bgRegEnabled')
                        : backgroundSettings.startup_registration === 'disabled'
                          ? t(lang, 'bgRegDisabled')
                          : t(lang, 'bgRegNotRegistered')}
                    </span>
                  </div>
                  <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                    {t(lang, 'bgParentDesc')}
                  </p>
                  <div className="mt-2.5 flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-[var(--win-ink-2)]">
                    <span>{t(lang, 'bgParentRegistryNote')}</span>
                    <span className="tabular-nums">
                      {t(lang, 'bgLastRunLabel')}:{' '}
                      <strong className="font-medium text-[var(--win-ink)]">
                        {backgroundSettings.last_post_boot_run_utc
                          ? formatDateTime(backgroundSettings.last_post_boot_run_utc, lang)
                          : t(lang, 'bgNeverRun')}
                      </strong>
                    </span>
                  </div>
                  {backgroundSettings.startup_command && (
                    <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[11px]">
                      <span className="text-[var(--win-ink-2)]">
                        {t(lang, 'bgParentCommandLabel')}:
                      </span>
                      <code className="break-all rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-card)] px-2 py-0.5 font-mono text-[10.5px] text-[var(--win-ink)]">
                        {backgroundSettings.startup_command}
                      </code>
                    </div>
                  )}
                </div>

                <FluentSwitch
                  checked={backgroundSettings.startup_task_enabled}
                  disabled={bgBusy}
                  label={t(lang, 'bgParentTitle')}
                  onChange={onToggleStartupTask}
                />
              </div>
            </div>

            {/* Child Rows connected with vertical rail (smoothly expands/collapses when parent toggles, #18, #10) */}
            <CollapsibleSection open={backgroundSettings.startup_task_enabled}>
              <div
                data-bg-child-settings="true"
                className="ml-5 space-y-3 border-l-2 border-[var(--win-stroke-strong)] pt-3 pl-5"
              >
                <div className="relative">
                  <div
                    aria-hidden="true"
                    className="absolute top-6 -left-[22px] h-[2px] w-5 bg-[var(--win-stroke-strong)]"
                  />
                  <div className="rounded-md border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] p-4 transition">
                    <div className="flex items-start justify-between gap-4">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <CornerDownRight className="h-3.5 w-3.5 shrink-0 text-[var(--win-ink-2)]" />
                          <span className="text-[13px] font-semibold text-[var(--win-ink)]">
                            {t(lang, 'bgChildTitle')}
                          </span>
                        </div>
                        <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                          {t(lang, 'bgChildDesc')}
                        </p>
                      </div>

                      <FluentSwitch
                        checked={backgroundSettings.post_boot_notify_enabled}
                        disabled={bgBusy}
                        label={t(lang, 'bgChildTitle')}
                        onChange={onTogglePostBootNotify}
                      />
                    </div>

                    {backgroundSettings.windows_notifications_enabled === false && (
                      <div
                        role="alert"
                        className="mt-3 flex flex-wrap items-center justify-between gap-3 rounded-md border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-3 py-2.5 text-[12px]"
                      >
                        <div className="flex min-w-0 flex-1 items-start gap-2">
                          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-warning)]" />
                          <span className="text-[var(--win-ink)]">
                            {t(lang, 'bgWinMutedWarning')}
                          </span>
                        </div>
                        <button
                          type="button"
                          onClick={() => onOpenWindowsSettings('ms-settings:notifications')}
                          className="win-control inline-flex shrink-0 items-center gap-1 px-2.5 py-1 text-[11.5px] font-medium"
                        >
                          {t(lang, 'bgWinOpenNotifLink')}
                          <ExternalLink className="h-3 w-3" />
                        </button>
                      </div>
                    )}
                  </div>
                </div>

                {/* Second Child Row: Optional Hibernate Resume Notification (Windows Scheduled Task) */}
                <div className="relative">
                  <div
                    aria-hidden="true"
                    className="absolute top-6 -left-[22px] h-[2px] w-5 bg-[var(--win-stroke-strong)]"
                  />
                  <div className="rounded-md border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] p-4 transition">
                    <div className="flex items-start justify-between gap-4">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <CornerDownRight className="h-3.5 w-3.5 shrink-0 text-[var(--win-ink-2)]" />
                          <span className="text-[13px] font-semibold text-[var(--win-ink)]">
                            {t(lang, 'bgHibernateTitle')}
                          </span>
                        </div>
                        <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                          {t(lang, 'bgHibernateDesc')}
                        </p>
                        <div className="mt-2 text-[11px] text-[var(--win-ink-2)]">
                          {t(lang, 'bgHibernateTaskNote')}
                        </div>
                        {backgroundSettings.hibernate_task_command && (
                          <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[11px]">
                            <span className="text-[var(--win-ink-2)]">
                              {t(lang, 'bgHibernateCommandLabel')}:
                            </span>
                            <code className="break-all rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-card)] px-2 py-0.5 font-mono text-[10.5px] text-[var(--win-ink)]">
                              {backgroundSettings.hibernate_task_command}
                            </code>
                          </div>
                        )}
                      </div>

                      <FluentSwitch
                        checked={backgroundSettings.hibernate_notify_enabled}
                        disabled={bgBusy || !onToggleHibernateNotify}
                        label={t(lang, 'bgHibernateTitle')}
                        onChange={(enabled) => onToggleHibernateNotify?.(enabled)}
                      />
                    </div>
                  </div>
                </div>
              </div>
            </CollapsibleSection>
          </div>

          {/* Windows Integration Footer */}
          <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-[var(--win-stroke)] pt-4">
            <div className="flex flex-wrap items-center gap-2 text-[12px]">
              <span className="font-medium text-[var(--win-ink)]">
                {t(lang, 'bgIdentityTitle')}
              </span>
              <span
                className={`rounded-[4px] border px-2 py-0.5 text-[10.5px] font-medium ${
                  backgroundSettings.windows_app_identity_registered
                    ? 'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]'
                    : 'border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] text-[var(--win-warning)]'
                }`}
              >
                {backgroundSettings.windows_app_identity_registered
                  ? t(lang, 'bgIdentityRegistered')
                  : t(lang, 'bgIdentityMissing')}
              </span>
              <code className="font-mono text-[10.5px] text-[var(--win-ink-2)]">
                io.github.ugospa.boottime
              </code>
            </div>

            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                disabled={bgBusy}
                onClick={onSendTestNotification}
                className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
              >
                <Bell className="h-3.5 w-3.5" />
                {t(lang, 'bgSendTestBtn')}
              </button>
              <button
                type="button"
                onClick={() => onOpenWindowsSettings('ms-settings:startupapps')}
                className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium"
              >
                {t(lang, 'bgOpenStartupSettingsBtn')}
                <ExternalLink className="h-3 w-3" />
              </button>
              <button
                type="button"
                onClick={() => onOpenWindowsSettings('ms-settings:notifications')}
                className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium"
              >
                {t(lang, 'bgOpenNotifSettingsBtn')}
                <ExternalLink className="h-3 w-3" />
              </button>
              <button
                type="button"
                disabled={bgBusy}
                onClick={onRepairIdentity}
                className={`${
                  backgroundSettings.windows_app_identity_registered
                    ? 'win-control'
                    : 'win-btn-accent'
                } inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-45`}
              >
                <Wrench className="h-3.5 w-3.5" />
                {t(lang, 'bgRepairBtn')}
              </button>
            </div>
          </div>

          {/* Launch Privileges (Administrator Mode) */}
          {onToggleAlwaysRunAsAdmin && (
            <div className="mt-4 border-t border-[var(--win-stroke)] pt-4">
              <div className="win-card-subtle flex items-start justify-between gap-4 p-4">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <Shield className="h-3.5 w-3.5 shrink-0 text-[var(--win-accent)]" />
                    <span className="text-[13px] font-semibold text-[var(--win-ink)]">
                      {t(lang, 'adminLaunchTitle')}
                    </span>
                    <span
                      className={`rounded-[4px] border px-2 py-0.5 text-[10.5px] font-medium ${
                        backgroundSettings.is_elevated
                          ? 'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]'
                          : 'border-[var(--win-stroke-strong)] bg-[var(--win-card)] text-[var(--win-ink-2)]'
                      }`}
                    >
                      {backgroundSettings.is_elevated
                        ? t(lang, 'adminStatusElevated')
                        : t(lang, 'adminStatusStandard')}
                    </span>
                  </div>
                  <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                    {t(lang, 'adminLaunchDesc')}
                  </p>
                  {!backgroundSettings.is_elevated && onRelaunchAsAdmin && (
                    <div className="mt-2.5">
                      <button
                        type="button"
                        disabled={bgBusy}
                        onClick={onRelaunchAsAdmin}
                        className={`${
                          backgroundSettings.always_run_as_admin
                            ? 'win-btn-accent'
                            : 'win-control'
                        } inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-45`}
                      >
                        <Shield className="h-3.5 w-3.5" />
                        {t(lang, 'adminRestartBtn')}
                      </button>
                    </div>
                  )}
                </div>
                <FluentSwitch
                  checked={backgroundSettings.always_run_as_admin}
                  disabled={bgBusy}
                  label={t(lang, 'adminLaunchTitle')}
                  onChange={onToggleAlwaysRunAsAdmin}
                />
              </div>
            </div>
          )}

          {/* Transparent Auto-Check & Beta Channel Toggles */}
          {updateSettings && (onToggleAutoCheckUpdates || onToggleIncludePrereleases) && (
            <div className="mt-4 space-y-3 border-t border-[var(--win-stroke)] pt-4">
              {onToggleAutoCheckUpdates && (
                <div className="win-card-subtle flex items-start justify-between gap-4 p-4">
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-[13px] font-semibold text-[var(--win-ink)]">
                        {t(lang, 'updateAutoCheckTitle')}
                      </span>
                    </div>
                    <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                      {t(lang, 'updateAutoCheckDesc')}
                    </p>
                    {updateSettings.skipped_version && (
                      <div className="mt-2 flex flex-wrap items-center gap-2 text-[11.5px] text-[var(--win-ink-2)]">
                        <span>
                          {t(lang, 'updateSkippedLabel', {
                            version: updateSettings.skipped_version,
                          })}
                        </span>
                        {onClearSkippedVersion && (
                          <button
                            type="button"
                            onClick={onClearSkippedVersion}
                            className="font-medium text-[var(--win-accent)] hover:underline"
                          >
                            {t(lang, 'updateRestoreReminderBtn')}
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                  <FluentSwitch
                    checked={updateSettings.auto_check_updates}
                    disabled={updateBusy}
                    label={t(lang, 'updateAutoCheckTitle')}
                    onChange={onToggleAutoCheckUpdates}
                  />
                </div>
              )}
              {onToggleIncludePrereleases && (
                <div
                  data-settings-row="include-prereleases"
                  className="win-card-subtle flex items-start justify-between gap-4 p-4"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-[13px] font-semibold text-[var(--win-ink)]">
                        {t(lang, 'updatePrereleaseTitle')}
                      </span>
                      <span className="rounded-[4px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--win-warning)]">
                        {t(lang, 'updatePrereleaseBadge')}
                      </span>
                    </div>
                    <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                      {t(lang, 'updatePrereleaseDesc')}
                    </p>
                  </div>
                  <FluentSwitch
                    checked={Boolean(updateSettings.include_prereleases)}
                    disabled={updateBusy}
                    label={t(lang, 'updatePrereleaseTitle')}
                    onChange={onToggleIncludePrereleases}
                  />
                </div>
              )}
            </div>
          )}
        </section>
      )}

      {/* History Database Card (separated from Diagnostic Logs, #20, unified header #28) */}
      <section className="win-card p-5" data-settings-card="history-db">
        <SettingsCardHeader
          icon={<Database className="h-4 w-4 text-[var(--win-accent)]" />}
          title={t(lang, 'dbCardTitle')}
          description={t(lang, 'dbCardDesc')}
          actions={
            <>
              {(onPickHistoryImport || onImportHistoryFile) && (
                <>
                  {!onPickHistoryImport && (
                    <input
                      ref={importFileInputRef}
                      type="file"
                      accept=".json,application/json"
                      onChange={(e) => void handleImportInputChange(e)}
                      className="hidden"
                      aria-label={t(lang, 'dbImportBtn')}
                    />
                  )}
                  <button
                    type="button"
                    onClick={() => {
                      if (onPickHistoryImport) {
                        onPickHistoryImport();
                      } else {
                        importFileInputRef.current?.click();
                      }
                    }}
                    disabled={importingHistory}
                    className="win-control inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-55"
                  >
                    {importingHistory ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin text-[var(--win-accent)]" />
                    ) : (
                      <Upload data-icon-motion="upload" className="h-3.5 w-3.5" />
                    )}
                    {importingHistory ? t(lang, 'dbImporting') : t(lang, 'dbImportBtn')}
                  </button>
                </>
              )}
              <button
                type="button"
                onClick={onExportJson}
                disabled={exportingHistory}
                className="win-control inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-55"
              >
                {exportingHistory ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin text-[var(--win-accent)]" />
                ) : (
                  <Download data-icon-motion="download" className="h-3.5 w-3.5" />
                )}
                {exportingHistory ? t(lang, 'dbExporting') : t(lang, 'dbExportBtn')}
              </button>
            </>
          }
        />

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

        <PathInfoRow
          label={t(lang, 'dbPathLabel')}
          path={overview.db_path}
          lang={lang}
          onReveal={onRevealExportedFile}
          onCopy={(p) => void onCopyText(p)}
        />

        {lastHistoryExport && (
          <ExportResultBanner
            record={lastHistoryExport}
            lang={lang}
            onReveal={onRevealExportedFile}
            onCopy={(p) => void onCopyText(p)}
          />
        )}

        {lastImport && (
          <div className="mt-3 flex flex-wrap items-center justify-between gap-2.5 rounded-md border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-3.5 py-2.5 text-[12px]">
            <div className="flex min-w-0 flex-1 items-start gap-2">
              <Check className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-success)]" />
              <div className="min-w-0 flex-1">
                <span className="font-semibold text-[var(--win-ink)]">
                  {t(lang, 'dbImportLastLabel')}:{' '}
                </span>
                <code className="select-text break-all font-mono text-[11px] text-[var(--win-ink)]">
                  {lastImport.fileName}
                </code>
                <span className="ml-2 font-mono text-[10.5px] tabular-nums text-[var(--win-ink-2)]">
                  (
                  {t(lang, 'dbImportLastSummary', {
                    inserted:
                      lastImport.report.boots_inserted +
                      lastImport.report.baselines_inserted +
                      lastImport.report.snapshots_inserted,
                    overwritten:
                      lastImport.report.boots_overwritten +
                      lastImport.report.baselines_overwritten +
                      lastImport.report.snapshots_overwritten,
                    skipped:
                      lastImport.report.boots_skipped +
                      lastImport.report.baselines_skipped +
                      lastImport.report.snapshots_skipped,
                  })}
                  )
                </span>
              </div>
            </div>
          </div>
        )}

        <div className="mt-3 flex items-start gap-2 rounded-md border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-3.5 py-2.5 text-[12px] text-[var(--win-ink)]">
          <Lock className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-success)]" />
          <div>
            <span className="font-semibold">{t(lang, 'dbUninstallNoteTitle')}: </span>
            <span className="text-[var(--win-ink-2)]">{t(lang, 'dbUninstallNoteBody')}</span>
          </div>
        </div>
      </section>

      {/* Diagnostic Logs Card (separated from History Database, #20, unified header #28) */}
      {onExportLogs && (
        <section className="win-card p-5" data-settings-card="diagnostic-logs">
          <SettingsCardHeader
            icon={<FileText className="h-4 w-4 text-[var(--win-accent)]" />}
            title={t(lang, 'logsCardTitle')}
            description={t(lang, 'logsCardDesc')}
            actions={
              <button
                type="button"
                onClick={onExportLogs}
                disabled={exportingLogs}
                className="win-control inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-55"
              >
                {exportingLogs ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin text-[var(--win-accent)]" />
                ) : (
                  <FileText className="h-3.5 w-3.5" />
                )}
                {exportingLogs ? t(lang, 'dbExportingLogs') : t(lang, 'dbExportLogsBtn')}
              </button>
            }
          />

          <PathInfoRow
            label={t(lang, 'logsPathLabel')}
            path={overview.log_path}
            lang={lang}
            onReveal={onRevealExportedFile}
            onCopy={(p) => void onCopyText(p)}
          />

          {lastLogExport && (
            <ExportResultBanner
              record={lastLogExport}
              lang={lang}
              onReveal={onRevealExportedFile}
              onCopy={(p) => void onCopyText(p)}
            />
          )}
        </section>
      )}

      {/* Argus-style AI Access (MCP) Settings Card (unified header #28) */}
      <section className="win-card p-5" data-settings-card="ai-mcp">
        <SettingsCardHeader
          icon={<Sparkles className="h-4 w-4 text-[var(--win-accent)]" />}
          title={t(lang, 'aiCardTitle')}
          badge={
            <span className="rounded-[4px] border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-success)]">
              {t(lang, 'aiCardBadge')}
            </span>
          }
          description={t(lang, 'aiCardDesc')}
          actions={
            mcpConfig ? (
              <>
                <button
                  type="button"
                  onClick={() => handleCopy('prompt', mcpConfig.ai_prompt)}
                  className="win-btn-accent inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap px-3 py-1.5 text-[12px] font-medium"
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
                  className="win-control inline-flex w-full items-center justify-center gap-1.5 whitespace-nowrap px-3 py-1.5 text-[12px] font-medium"
                >
                  {copiedField === 'json' ? (
                    <Check className="h-3.5 w-3.5" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  {t(lang, 'aiCopyJsonBtn')}
                </button>
              </>
            ) : undefined
          }
        />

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

function SettingsCardHeader({
  icon,
  title,
  badge,
  description,
  actions,
}: {
  icon: ReactNode;
  title: string;
  badge?: ReactNode;
  description: string;
  actions?: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between sm:gap-5">
      <div className="flex min-w-0 flex-1 items-start gap-2.5">
        <div className="mt-0.5 shrink-0">{icon}</div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">{title}</h2>
            {badge}
          </div>
          <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
            {description}
          </p>
        </div>
      </div>
      {actions && (
        <div
          data-card-actions="vertical"
          className="flex shrink-0 flex-col items-stretch gap-2 sm:min-w-[184px]"
        >
          {actions}
        </div>
      )}
    </div>
  );
}

function PathInfoRow({
  label,
  path,
  lang,
  onReveal,
  onCopy,
}: {
  label: string;
  path: string;
  lang: Lang;
  onReveal?: (path: string) => void;
  onCopy: (path: string) => void;
}) {
  return (
    <div className="win-card-subtle mt-3 flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-[12px]">
      <div className="min-w-0 flex-1">
        <span className="text-[var(--win-ink-2)]">{label}: </span>
        <code className="select-text break-all font-mono text-[11px] text-[var(--win-ink)]">
          {path}
        </code>
      </div>
      <div className="flex shrink-0 flex-wrap gap-1.5">
        {onReveal && (
          <button
            type="button"
            onClick={() => onReveal(path)}
            className="win-control inline-flex items-center gap-1 px-2 py-1 text-[11px] font-medium"
          >
            <FolderOpen className="h-3 w-3" />
            <span>{t(lang, 'dbOpenFolderBtn')}</span>
          </button>
        )}
        <button
          type="button"
          onClick={() => onCopy(path)}
          className="win-control inline-flex items-center gap-1 px-2 py-1 text-[11px] font-medium"
        >
          <Copy className="h-3 w-3" />
          <span>{t(lang, 'dbCopyPathBtn')}</span>
        </button>
      </div>
    </div>
  );
}

function ExportResultBanner({
  record,
  lang,
  onReveal,
  onCopy,
}: {
  record: Pick<ExportHistoryResultDto, 'path' | 'file_name' | 'bytes'>;
  lang: Lang;
  onReveal?: (path: string) => void;
  onCopy: (path: string) => void;
}) {
  return (
    <div className="mt-3 flex flex-wrap items-center justify-between gap-2.5 rounded-md border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-3.5 py-2.5 text-[12px]">
      <div className="flex min-w-0 flex-1 items-start gap-2">
        <Check className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-success)]" />
        <div className="min-w-0 flex-1">
          <span className="font-semibold text-[var(--win-ink)]">
            {t(lang, 'dbLastExportLabel')}:{' '}
          </span>
          <code className="select-text break-all font-mono text-[11px] text-[var(--win-ink)]">
            {record.path}
          </code>
          <span className="ml-2 font-mono text-[10.5px] tabular-nums text-[var(--win-ink-2)]">
            ({formatBytes(record.bytes)})
          </span>
        </div>
      </div>
      <div className="flex shrink-0 flex-wrap gap-1.5">
        {onReveal && (
          <button
            type="button"
            onClick={() => onReveal(record.path)}
            className="win-control inline-flex items-center gap-1 px-2.5 py-1 text-[11.5px] font-medium"
          >
            <FolderOpen className="h-3 w-3" />
            <span>{t(lang, 'dbOpenFolderBtn')}</span>
          </button>
        )}
        <button
          type="button"
          onClick={() => onCopy(record.path)}
          className="win-control inline-flex items-center gap-1 px-2.5 py-1 text-[11.5px] font-medium"
        >
          <Copy className="h-3 w-3" />
          <span>{t(lang, 'dbCopyPathBtn')}</span>
        </button>
      </div>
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

function FluentSwitch({
  checked,
  disabled,
  label,
  onChange,
}: {
  checked: boolean;
  disabled?: boolean;
  label: string;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="win-switch"
    >
      <span className="win-switch-thumb" />
    </button>
  );
}
