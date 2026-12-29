import { describe, expect, it } from 'vitest';
import { t, translations } from '../i18n';

describe('i18n key parity', () => {
  const enKeys = Object.keys(translations['en-US']).sort();
  const zhKeys = Object.keys(translations['zh-CN']).sort();

  it('has identical keys between en-US and zh-CN', () => {
    expect(zhKeys).toEqual(enKeys);
  });

  it('has non-empty translations for every key', () => {
    for (const key of enKeys) {
      const k = key as keyof typeof translations['en-US'];
      expect(translations['en-US'][k].trim().length, `en-US.${key}`).toBeGreaterThan(0);
      expect(translations['zh-CN'][k].trim().length, `zh-CN.${key}`).toBeGreaterThan(0);
    }
  });

  it('preserves placeholder variables across locales', () => {
    const extractVars = (str: string) =>
      [...str.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

    for (const key of enKeys) {
      const k = key as keyof typeof translations['en-US'];
      expect(extractVars(translations['zh-CN'][k]), `placeholders for ${key}`).toEqual(
        extractVars(translations['en-US'][k]),
      );
    }
  });

  it('interpolates variables with t()', () => {
    expect(t('en-US', 'toggleConfirmDisabled', { name: 'OneDrive' })).toContain('OneDrive');
    expect(t('zh-CN', 'toggleConfirmDisabled', { name: 'OneDrive' })).toContain('OneDrive');
  });
});
