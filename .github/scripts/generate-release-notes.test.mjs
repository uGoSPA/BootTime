import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  extractChangelogSection,
  formatAssetsSection,
  generateReleaseNotes,
  parseWhatsNewReleases,
} from './generate-release-notes.mjs';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const WHATS_NEW_SOURCE = fs.readFileSync(
  path.join(REPO_ROOT, 'apps/desktop/src/data/whatsNew.ts'),
  'utf8'
);
const CHANGELOG_SOURCE = fs.readFileSync(path.join(REPO_ROOT, 'CHANGELOG.md'), 'utf8');

test('parses WHATS_NEW_RELEASES including escaped apostrophes', () => {
  const releases = parseWhatsNewReleases(WHATS_NEW_SOURCE);
  assert.ok(releases.length >= 5, 'expected multiple historical releases');

  const v390 = releases.find((r) => r.version === '3.9.0');
  assert.ok(v390, 'expected 3.9.0 entry');
  assert.equal(v390.highlights['en-US'].length, 3);
  assert.equal(v390.highlights['zh-CN'].length, 3);

  const v380 = releases.find((r) => r.version === '3.8.0');
  assert.ok(v380, 'expected 3.8.0 entry');
  assert.match(v380.highlights['en-US'][0], /Overview's slowdown ranking/);
});

test('generates bilingual GitHub Release notes matching update.rs headings', () => {
  const notes = generateReleaseNotes({
    version: '3.9.0',
    whatsNewSource: WHATS_NEW_SOURCE,
    changelogSource: CHANGELOG_SOURCE,
    artifactNames: [
      'BootTime_3.9.0_arm64-cli.zip',
      'BootTime_3.9.0_arm64-portable.zip',
      'BootTime_3.9.0_arm64-setup.exe',
      'BootTime_3.9.0_x64-cli.zip',
      'BootTime_3.9.0_x64-portable.zip',
      'BootTime_3.9.0_x64-setup.exe',
      'SHA256SUMS.txt',
    ],
    repo: 'uGoSPA/BootTime',
    prevTag: 'v3.8.0',
    tag: 'v3.9.0',
  });

  assert.match(notes, /^## Highlights\n\n- \*\*History JSON Import/);
  assert.match(notes, /\n\n## 更新说明（中文）\n\n- \*\*支持历史数据 JSON 导入/);
  assert.match(
    notes,
    /\n\n## Assets\n\n- `BootTime_3\.9\.0_x64-setup\.exe` \/ `BootTime_3\.9\.0_arm64-setup\.exe`/
  );
  assert.match(
    notes,
    /\*\*Full Changelog\*\*: https:\/\/github\.com\/uGoSPA\/BootTime\/compare\/v3\.8\.0\.\.\.v3\.9\.0\n$/
  );
});

test('falls back to CHANGELOG.md when version is absent from whatsNew.ts', () => {
  const notes = generateReleaseNotes({
    version: '3.9.0',
    whatsNewSource: 'export const WHATS_NEW_RELEASES = [];',
    changelogSource: CHANGELOG_SOURCE,
    artifactNames: ['SHA256SUMS.txt'],
    repo: 'uGoSPA/BootTime',
    prevTag: 'v3.8.0',
    tag: 'v3.9.0',
  });

  assert.match(notes, /^## Highlights\n\n### Added/);
  assert.doesNotMatch(notes, /## 3\.8\.0/);
  assert.match(notes, /## Assets\n\n- `SHA256SUMS\.txt`/);
});

test('extractChangelogSection stops at next version heading', () => {
  const section = extractChangelogSection(CHANGELOG_SOURCE, '3.8.0');
  assert.ok(section);
  assert.match(section, /Keyboard shortcuts/);
  assert.doesNotMatch(section, /3\.7\.2/);
});

test('formatAssetsSection keeps x64 before arm64 and preserves unknown artifacts', () => {
  const section = formatAssetsSection([
    'BootTime_4.0.0_arm64-setup.exe',
    'BootTime_4.0.0_x64-setup.exe',
    'extra-artifact.sig',
  ]);
  assert.match(section, /`BootTime_4\.0\.0_x64-setup\.exe` \/ `BootTime_4\.0\.0_arm64-setup\.exe`/);
  assert.match(section, /- `extra-artifact\.sig`/);
});
