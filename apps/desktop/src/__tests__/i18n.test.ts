import { describe, expect, it } from 'vitest';
import {
  applyLocaleToDocument,
  getLocaleMeta,
  resolveLocale,
  SUPPORTED_LOCALES,
  t,
  translations,
  type TranslationKeys,
} from '../i18n';

describe('i18n locale catalog and key parity', () => {
  const enKeys = Object.keys(translations['en-US']).sort();

  it('has identical keys across every supported locale', () => {
    expect(SUPPORTED_LOCALES.length).toBeGreaterThanOrEqual(2);
    for (const meta of SUPPORTED_LOCALES) {
      const keys = Object.keys(translations[meta.id]).sort();
      expect(keys, `keys for ${meta.id}`).toEqual(enKeys);
    }
  });

  it('has non-empty translations for every key across all locales', () => {
    for (const meta of SUPPORTED_LOCALES) {
      for (const key of enKeys) {
        const k = key as TranslationKeys;
        expect(translations[meta.id][k].trim().length, `${meta.id}.${key}`).toBeGreaterThan(0);
      }
    }
  });

  it('preserves placeholder variables across all locales', () => {
    const extractVars = (str: string) =>
      [...str.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

    for (const meta of SUPPORTED_LOCALES) {
      if (meta.id === 'en-US') continue;
      for (const key of enKeys) {
        const k = key as TranslationKeys;
        expect(extractVars(translations[meta.id][k]), `${meta.id} placeholders for ${key}`).toEqual(
          extractVars(translations['en-US'][k]),
        );
      }
    }
  });

  it('resolves BCP-47 tags, prefixes, POSIX variants, and unknown tags cleanly', () => {
    expect(resolveLocale('en-US')).toBe('en-US');
    expect(resolveLocale('en-GB')).toBe('en-US');
    expect(resolveLocale('en')).toBe('en-US');
    expect(resolveLocale('zh-CN')).toBe('zh-CN');
    expect(resolveLocale('zh_CN.UTF-8')).toBe('zh-CN');
    expect(resolveLocale('zh-Hans')).toBe('zh-CN');
    expect(resolveLocale('zh')).toBe('zh-CN');
    expect(resolveLocale('fr-FR')).toBe('en-US');
    expect(resolveLocale('C.UTF-8')).toBe('en-US');
    expect(resolveLocale('')).toBe('en-US');
    expect(resolveLocale(null)).toBe('en-US');
  });

  it('exposes formatting metadata and applies document lang/dir attributes', () => {
    expect(getLocaleMeta('en-US').secondsUnit).toBe(' s');
    expect(getLocaleMeta('en-US').listSeparator).toBe(', ');
    expect(getLocaleMeta('zh-CN').secondsUnit).toBe(' 秒');
    expect(getLocaleMeta('zh-CN').listSeparator).toBe('、');
    expect(getLocaleMeta('zh-CN').fallbackChain).toEqual(['zh-CN', 'en-US']);

    const mockEl = { lang: '', dir: '' } as unknown as HTMLElement;
    applyLocaleToDocument('zh-CN', { documentElement: mockEl });
    expect(mockEl.lang).toBe('zh-CN');
    expect(mockEl.dir).toBe('ltr');
    applyLocaleToDocument('en-US', { documentElement: mockEl });
    expect(mockEl.lang).toBe('en-US');
    expect(mockEl.dir).toBe('ltr');
  });

  it('interpolates variables with t()', () => {
    expect(t('en-US', 'toggleConfirmDisabled', { name: 'OneDrive' })).toContain('OneDrive');
    expect(t('zh-CN', 'toggleConfirmDisabled', { name: 'OneDrive' })).toContain('OneDrive');
  });
});
