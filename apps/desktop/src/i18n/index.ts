import { enUS, type TranslationKeys } from './locales/en-US';
import { zhCN } from './locales/zh-CN';

export type { TranslationKeys };

export type TextDirection = 'ltr' | 'rtl';

export type LocaleId = 'en-US' | 'zh-CN';
export type Lang = LocaleId;

export interface LocaleMeta {
  id: LocaleId;
  nativeName: string;
  dir: TextDirection;
  secondsUnit: string;
  listSeparator: string;
  fallbackChain: readonly LocaleId[];
}

export const SUPPORTED_LOCALES: readonly LocaleMeta[] = [
  {
    id: 'zh-CN',
    nativeName: '简体中文',
    dir: 'ltr',
    secondsUnit: ' 秒',
    listSeparator: '、',
    fallbackChain: ['zh-CN', 'en-US'],
  },
  {
    id: 'en-US',
    nativeName: 'English',
    dir: 'ltr',
    secondsUnit: ' s',
    listSeparator: ', ',
    fallbackChain: ['en-US'],
  },
] as const;

const LOCALE_META_BY_ID: Record<LocaleId, LocaleMeta> = SUPPORTED_LOCALES.reduce(
  (acc, meta) => {
    acc[meta.id] = meta;
    return acc;
  },
  {} as Record<LocaleId, LocaleMeta>,
);

const LANG_STORAGE_KEY = 'boottime.lang';

export const translations: Record<LocaleId, Record<TranslationKeys, string>> = {
  'en-US': enUS,
  'zh-CN': zhCN,
};

export function getLocaleMeta(lang: LocaleId): LocaleMeta {
  return LOCALE_META_BY_ID[lang] ?? LOCALE_META_BY_ID['en-US'];
}

export function resolveLocale(raw: string | null | undefined): LocaleId {
  if (!raw) return 'en-US';
  const normalized = raw.trim().split(/[.@]/)[0]?.replace(/_/g, '-').toLowerCase() ?? '';
  if (!normalized || normalized === 'c' || normalized === 'posix') return 'en-US';

  const exact = SUPPORTED_LOCALES.find((meta) => meta.id.toLowerCase() === normalized);
  if (exact) return exact.id;

  const primary = normalized.split('-')[0];
  const prefixMatch = SUPPORTED_LOCALES.find(
    (meta) => meta.id.toLowerCase().split('-')[0] === primary,
  );
  return prefixMatch ? prefixMatch.id : 'en-US';
}

export function detectInitialLang(): Lang {
  if (typeof window !== 'undefined') {
    try {
      const saved = window.localStorage.getItem(LANG_STORAGE_KEY);
      if (saved && saved.trim().length > 0) {
        return resolveLocale(saved);
      }
    } catch {
      // ignore storage errors
    }
    return resolveLocale(window.navigator?.language);
  }
  return 'en-US';
}

export function persistLang(lang: Lang): void {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(LANG_STORAGE_KEY, lang);
  } catch {
    // ignore storage errors
  }
}

export function applyLocaleToDocument(
  lang: Lang,
  doc: Pick<Document, 'documentElement'> | undefined = typeof document !== 'undefined'
    ? document
    : undefined,
): void {
  const el = doc?.documentElement;
  if (!el) return;
  const meta = getLocaleMeta(lang);
  el.lang = meta.id;
  el.dir = meta.dir;
}

export function t(
  lang: Lang,
  key: TranslationKeys,
  vars?: Record<string, string | number>,
): string {
  const chain = getLocaleMeta(lang).fallbackChain;
  let raw: string | undefined;
  for (const candidate of chain) {
    const val = translations[candidate]?.[key];
    if (val !== undefined && val !== '') {
      raw = val;
      break;
    }
  }
  const resolved = raw ?? translations['en-US'][key] ?? key;
  if (!vars) return resolved;
  return resolved.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? `{${k}}`));
}
