import {
  ExternalLink,
  GitBranch,
  Keyboard,
  Layers,
  Scale,
  ShieldCheck,
  Tag,
} from 'lucide-react';
import logoUrl from '../assets/boottime.svg?inline';
import { t, type Lang, type TranslationKeys } from '../i18n';

export const APP_VERSION = '3.2.0';

const REPO_URL = 'https://github.com/uGoSPA/BootTime';
const RELEASES_URL = `${REPO_URL}/releases`;
const ISSUES_URL = `${REPO_URL}/issues`;

export function AboutPage({ lang }: { lang: Lang }) {
  const techRows: Array<{ label: TranslationKeys; value: TranslationKeys }> = [
    { label: 'aboutEngineLabel', value: 'aboutEngineValue' },
    { label: 'aboutUiLabel', value: 'aboutUiValue' },
    { label: 'aboutCliLabel', value: 'aboutCliValue' },
    { label: 'aboutFootprintLabel', value: 'aboutFootprintValue' },
  ];

  const shortcuts: Array<{ keys: string; label: TranslationKeys }> = [
    { keys: 'Ctrl+1', label: 'navOverview' },
    { keys: 'Ctrl+2', label: 'navWaterfall' },
    { keys: 'Ctrl+3', label: 'navStartup' },
    { keys: 'Ctrl+4', label: 'navSettings' },
    { keys: 'Ctrl+5', label: 'navAbout' },
  ];

  return (
    <div className="space-y-5">
      <header>
        <h1 className="text-[24px] leading-tight font-semibold tracking-tight text-[var(--win-ink)]">
          {t(lang, 'aboutTitle')}
        </h1>
        <p className="mt-1 text-[13px] text-[var(--win-ink-2)]">{t(lang, 'aboutSubtitle')}</p>
      </header>

      {/* Identity Card */}
      <section className="win-card p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-4">
            <img
              src={logoUrl}
              alt="BootTime"
              className="h-14 w-14 shrink-0 select-none"
            />
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-[18px] font-semibold tracking-tight text-[var(--win-ink)]">
                  {t(lang, 'appTitle')}
                </h2>
                <span className="inline-flex items-center gap-1 rounded-[4px] border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--win-accent)]">
                  <Tag className="h-3 w-3" />
                  {t(lang, 'aboutVersionLabel')} v{APP_VERSION}
                </span>
              </div>
              <p className="mt-1 max-w-xl text-[12.5px] text-[var(--win-ink-2)]">
                {t(lang, 'aboutSubtitle')}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <a
              href={REPO_URL}
              target="_blank"
              rel="noopener noreferrer"
              className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium no-underline"
            >
              <GitBranch className="h-3.5 w-3.5 text-[var(--win-accent)]" />
              {t(lang, 'aboutRepoBtn')}
              <ExternalLink className="h-3 w-3 text-[var(--win-ink-3)]" />
            </a>
            <a
              href={RELEASES_URL}
              target="_blank"
              rel="noopener noreferrer"
              className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium no-underline"
            >
              {t(lang, 'aboutReleasesBtn')}
              <ExternalLink className="h-3 w-3 text-[var(--win-ink-3)]" />
            </a>
            <a
              href={ISSUES_URL}
              target="_blank"
              rel="noopener noreferrer"
              className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium no-underline"
            >
              {t(lang, 'aboutIssuesBtn')}
              <ExternalLink className="h-3 w-3 text-[var(--win-ink-3)]" />
            </a>
          </div>
        </div>
      </section>

      {/* Architecture + Shortcuts */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <section className="win-card p-5">
          <div className="flex items-center gap-2">
            <Layers className="h-4 w-4 text-[var(--win-accent)]" />
            <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
              {t(lang, 'aboutTechTitle')}
            </h2>
          </div>
          <dl className="mt-4 divide-y divide-[var(--win-stroke)]">
            {techRows.map((row) => (
              <div
                key={row.label}
                className="flex flex-wrap items-baseline justify-between gap-2 py-2.5 text-[12.5px] first:pt-0 last:pb-0"
              >
                <dt className="text-[var(--win-ink-2)]">{t(lang, row.label)}</dt>
                <dd className="text-right font-medium text-[var(--win-ink)]">
                  {t(lang, row.value)}
                </dd>
              </div>
            ))}
          </dl>
        </section>

        <section className="win-card p-5">
          <div className="flex items-center gap-2">
            <Keyboard className="h-4 w-4 text-[var(--win-accent)]" />
            <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
              {t(lang, 'aboutShortcutsTitle')}
            </h2>
          </div>
          <ul className="mt-4 divide-y divide-[var(--win-stroke)]">
            {shortcuts.map((item) => (
              <li
                key={item.keys}
                className="flex items-center justify-between gap-3 py-2 text-[12.5px] first:pt-0 last:pb-0"
              >
                <span className="text-[var(--win-ink-2)]">{t(lang, item.label)}</span>
                <kbd className="rounded-[4px] border border-[var(--win-control-stroke)] border-b-[var(--win-control-stroke-bottom)] bg-[var(--win-control)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--win-ink)]">
                  {item.keys}
                </kbd>
              </li>
            ))}
          </ul>
        </section>
      </div>

      {/* Privacy & License */}
      <section className="win-card space-y-4 p-5">
        <div className="flex items-start gap-2.5">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-success)]" />
          <div>
            <h2 className="text-[14px] font-semibold text-[var(--win-ink)]">
              {t(lang, 'aboutSafetyTitle')}
            </h2>
            <p className="mt-1 text-[12.5px] leading-relaxed text-[var(--win-ink-2)]">
              {t(lang, 'aboutPrivacyBody')}
            </p>
          </div>
        </div>

        <div className="border-t border-[var(--win-stroke)] pt-4">
          <div className="flex items-start gap-2.5">
            <Scale className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-ink-2)]" />
            <div>
              <h2 className="text-[14px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'aboutLicenseTitle')}
              </h2>
              <p className="mt-1 text-[12.5px] leading-relaxed text-[var(--win-ink-2)]">
                {t(lang, 'aboutLicenseBody')}
              </p>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
