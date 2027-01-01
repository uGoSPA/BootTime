#!/usr/bin/env node
/**
 * Extracts localized GitHub Release notes for BootTime from
 * `apps/desktop/src/data/whatsNew.ts` (preferred, bilingual en-US + zh-CN)
 * with automatic fallback to `CHANGELOG.md`, then appends an `## Assets`
 * summary and `**Full Changelog**` comparison link.
 *
 * Output headings (`## Highlights`, `## 更新说明（中文）`, `## Assets`) match the
 * section classifier in `crates/boottime-core/src/update.rs`.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function unescapeJsString(raw) {
  let out = '';
  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i];
    if (ch !== '\\') {
      out += ch;
      continue;
    }
    i += 1;
    if (i >= raw.length) break;
    const esc = raw[i];
    switch (esc) {
      case 'n':
        out += '\n';
        break;
      case 'r':
        out += '\r';
        break;
      case 't':
        out += '\t';
        break;
      case 'b':
        out += '\b';
        break;
      case 'f':
        out += '\f';
        break;
      case 'v':
        out += '\v';
        break;
      case '0':
        out += '\0';
        break;
      case "'":
      case '"':
      case '`':
      case '\\':
        out += esc;
        break;
      case 'x': {
        const hex = raw.slice(i + 1, i + 3);
        if (/^[0-9a-fA-F]{2}$/.test(hex)) {
          out += String.fromCharCode(Number.parseInt(hex, 16));
          i += 2;
        } else {
          out += esc;
        }
        break;
      }
      case 'u': {
        if (raw[i + 1] === '{') {
          const close = raw.indexOf('}', i + 2);
          if (close !== -1) {
            const hex = raw.slice(i + 2, close);
            if (/^[0-9a-fA-F]+$/.test(hex)) {
              out += String.fromCodePoint(Number.parseInt(hex, 16));
              i = close;
              break;
            }
          }
        }
        const hex = raw.slice(i + 1, i + 5);
        if (/^[0-9a-fA-F]{4}$/.test(hex)) {
          out += String.fromCharCode(Number.parseInt(hex, 16));
          i += 4;
        } else {
          out += esc;
        }
        break;
      }
      case '\n':
        break;
      case '\r':
        if (raw[i + 1] === '\n') i += 1;
        break;
      default:
        out += esc;
        break;
    }
  }
  return out;
}

function tokenizeJsLiterals(source, startIndex) {
  const tokens = [];
  let i = startIndex;
  const len = source.length;

  while (i < len) {
    const ch = source[i];
    if (/\s/.test(ch)) {
      i += 1;
      continue;
    }
    if (ch === '/' && source[i + 1] === '/') {
      const nl = source.indexOf('\n', i + 2);
      i = nl === -1 ? len : nl + 1;
      continue;
    }
    if (ch === '/' && source[i + 1] === '*') {
      const end = source.indexOf('*/', i + 2);
      i = end === -1 ? len : end + 2;
      continue;
    }
    if (ch === "'" || ch === '"' || ch === '`') {
      const quote = ch;
      let j = i + 1;
      while (j < len) {
        if (source[j] === '\\') {
          j += 2;
          continue;
        }
        if (source[j] === quote) break;
        j += 1;
      }
      if (j >= len) {
        throw new Error(`Unterminated string literal at offset ${i}`);
      }
      tokens.push({ type: 'string', value: unescapeJsString(source.slice(i + 1, j)) });
      i = j + 1;
      continue;
    }
    if ('{}[]:,;'.includes(ch)) {
      tokens.push({ type: 'punct', value: ch });
      i += 1;
      continue;
    }
    if (/[A-Za-z_$]/.test(ch)) {
      let j = i + 1;
      while (j < len && /[A-Za-z0-9_$-]/.test(source[j])) {
        j += 1;
      }
      tokens.push({ type: 'ident', value: source.slice(i, j) });
      i = j;
      continue;
    }
    throw new Error(`Unexpected character '${ch}' at offset ${i}`);
  }

  return tokens;
}

/**
 * Safely parses the `WHATS_NEW_RELEASES` array literal from `whatsNew.ts`
 * without executing TypeScript/JavaScript code.
 */
export function parseWhatsNewReleases(tsSource) {
  const declMatch = /export\s+const\s+WHATS_NEW_RELEASES\b[^=]*=/.exec(tsSource);
  if (!declMatch) return [];

  const startIndex = declMatch.index + declMatch[0].length;
  const arrayStart = tsSource.indexOf('[', startIndex);
  if (arrayStart === -1) return [];

  // Bound tokenization to the top-level `[...]` array literal so subsequent
  // TypeScript functions/expressions in the file do not need to be tokenized.
  let depth = 0;
  let inQuote = null;
  let endIndex = -1;
  for (let i = arrayStart; i < tsSource.length; i += 1) {
    const ch = tsSource[i];
    if (inQuote) {
      if (ch === '\\') {
        i += 1;
      } else if (ch === inQuote) {
        inQuote = null;
      }
      continue;
    }
    if (ch === '/' && tsSource[i + 1] === '/') {
      const nl = tsSource.indexOf('\n', i + 2);
      if (nl === -1) break;
      i = nl;
      continue;
    }
    if (ch === '/' && tsSource[i + 1] === '*') {
      const close = tsSource.indexOf('*/', i + 2);
      if (close === -1) break;
      i = close + 1;
      continue;
    }
    if (ch === "'" || ch === '"' || ch === '`') {
      inQuote = ch;
      continue;
    }
    if (ch === '[') {
      depth += 1;
    } else if (ch === ']') {
      depth -= 1;
      if (depth === 0) {
        endIndex = i + 1;
        break;
      }
    }
  }
  if (endIndex === -1) {
    throw new Error('Could not find closing bracket for WHATS_NEW_RELEASES');
  }

  const tokens = tokenizeJsLiterals(tsSource.slice(arrayStart, endIndex), 0);
  let pos = 0;

  function peek() {
    return tokens[pos];
  }
  function next() {
    const tok = tokens[pos];
    pos += 1;
    return tok;
  }
  function expectPunct(ch) {
    const tok = next();
    if (!tok || tok.type !== 'punct' || tok.value !== ch) {
      throw new Error(`Expected '${ch}', got ${JSON.stringify(tok)}`);
    }
  }

  function parseValue() {
    const tok = peek();
    if (!tok) throw new Error('Unexpected end of tokens');
    if (tok.type === 'string') {
      next();
      return tok.value;
    }
    if (tok.type === 'punct' && tok.value === '[') {
      return parseArray();
    }
    if (tok.type === 'punct' && tok.value === '{') {
      return parseObject();
    }
    if (tok.type === 'ident') {
      next();
      if (tok.value === 'true') return true;
      if (tok.value === 'false') return false;
      if (tok.value === 'null') return null;
      return tok.value;
    }
    throw new Error(`Unexpected token ${JSON.stringify(tok)}`);
  }

  function parseArray() {
    expectPunct('[');
    const items = [];
    while (peek() && !(peek().type === 'punct' && peek().value === ']')) {
      items.push(parseValue());
      if (peek()?.type === 'punct' && peek().value === ',') {
        next();
      } else {
        break;
      }
    }
    expectPunct(']');
    return items;
  }

  function parseObject() {
    expectPunct('{');
    const obj = {};
    while (peek() && !(peek().type === 'punct' && peek().value === '}')) {
      const keyTok = next();
      if (!keyTok || (keyTok.type !== 'string' && keyTok.type !== 'ident')) {
        throw new Error(`Expected object key, got ${JSON.stringify(keyTok)}`);
      }
      expectPunct(':');
      obj[keyTok.value] = parseValue();
      if (peek()?.type === 'punct' && peek().value === ',') {
        next();
      } else {
        break;
      }
    }
    expectPunct('}');
    return obj;
  }

  const parsed = parseArray();
  return Array.isArray(parsed) ? parsed : [];
}

/**
 * Extracts the markdown body under `## <version> ...` from `CHANGELOG.md`.
 */
export function extractChangelogSection(changelogSource, version) {
  if (!changelogSource) return null;
  const cleanVersion = version.replace(/^v/, '');
  const lines = changelogSource.replace(/\r\n/g, '\n').split('\n');
  const headingRe = new RegExp(`^##\\s+\\[?v?${escapeRegExp(cleanVersion)}\\]?(?:\\s|$|-)`);

  let startLine = -1;
  for (let i = 0; i < lines.length; i += 1) {
    if (headingRe.test(lines[i])) {
      startLine = i + 1;
      break;
    }
  }
  if (startLine === -1) return null;

  let endLine = lines.length;
  for (let i = startLine; i < lines.length; i += 1) {
    if (/^##\s+/.test(lines[i])) {
      endLine = i;
      break;
    }
  }

  const body = lines.slice(startLine, endLine).join('\n').trim();
  return body.length > 0 ? body : null;
}

function sortByArchOrder(names) {
  const rank = (name) => {
    if (/_x64[-.]/.test(name)) return 0;
    if (/_arm64[-.]/.test(name)) return 1;
    return 2;
  };
  return [...names].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}

export function formatAssetsSection(artifactNames) {
  if (!artifactNames || artifactNames.length === 0) return '';

  const remaining = new Set(artifactNames);
  const takeMatching = (predicate) => {
    const matched = sortByArchOrder([...remaining].filter(predicate));
    for (const name of matched) remaining.delete(name);
    return matched;
  };

  const lines = [];
  const groups = [
    {
      files: takeMatching((n) => n.endsWith('-setup.exe')),
      desc: 'Full Windows desktop installer (NSIS) bundling `BootTime.exe` + `bin/boottime.exe`',
    },
    {
      files: takeMatching((n) => n.endsWith('-portable.zip')),
      desc: 'Portable desktop + CLI archive',
    },
    {
      files: takeMatching((n) => n.endsWith('-cli.zip')),
      desc: 'Standalone CLI + read-only MCP server archive',
    },
    {
      files: takeMatching((n) => n === 'SHA256SUMS.txt'),
      desc: 'SHA-256 checksums for all release artifacts',
    },
  ];

  for (const { files, desc } of groups) {
    if (files.length > 0) {
      const joined = files.map((f) => `\`${f}\``).join(' / ');
      lines.push(`- ${joined} — ${desc}`);
    }
  }

  for (const extra of [...remaining].sort((a, b) => a.localeCompare(b))) {
    lines.push(`- \`${extra}\``);
  }

  return lines.length > 0 ? `## Assets\n\n${lines.join('\n')}` : '';
}

export function generateReleaseNotes({
  version,
  whatsNewSource = '',
  changelogSource = '',
  artifactNames = [],
  repo = '',
  prevTag = '',
  tag = '',
}) {
  const cleanVersion = version.replace(/^v/, '').trim();
  const resolvedTag = (tag || `v${cleanVersion}`).trim();
  const sections = [];

  let foundNotes = false;
  if (whatsNewSource) {
    const releases = parseWhatsNewReleases(whatsNewSource);
    const match = releases.find((r) => r && r.version === cleanVersion);
    const enItems = match?.highlights?.['en-US'];
    const zhItems = match?.highlights?.['zh-CN'];

    if (Array.isArray(enItems) && enItems.length > 0) {
      sections.push(`## Highlights\n\n${enItems.map((item) => `- ${item}`).join('\n')}`);
      foundNotes = true;
    }
    if (Array.isArray(zhItems) && zhItems.length > 0) {
      sections.push(`## 更新说明（中文）\n\n${zhItems.map((item) => `- ${item}`).join('\n')}`);
      foundNotes = true;
    }
  }

  if (!foundNotes && changelogSource) {
    const changelogSection = extractChangelogSection(changelogSource, cleanVersion);
    if (changelogSection) {
      sections.push(`## Highlights\n\n${changelogSection}`);
      foundNotes = true;
    }
  }

  if (!foundNotes) {
    console.warn(
      `Warning: no release notes found for version ${cleanVersion} in whatsNew.ts or CHANGELOG.md`
    );
  }

  const assetsSection = formatAssetsSection(artifactNames);
  if (assetsSection) {
    sections.push(assetsSection);
  }

  const cleanPrevTag = prevTag.trim();
  const cleanRepo = repo.trim();
  if (cleanRepo && cleanPrevTag && resolvedTag && cleanPrevTag !== resolvedTag) {
    sections.push(
      `**Full Changelog**: https://github.com/${cleanRepo}/compare/${cleanPrevTag}...${resolvedTag}`
    );
  }

  return sections.length > 0 ? `${sections.join('\n\n')}\n` : '';
}

function parseCliArgs(argv) {
  const opts = {
    version: '',
    tag: '',
    prevTag: '',
    repo: '',
    artifactsDir: '',
    whatsNewPath: 'apps/desktop/src/data/whatsNew.ts',
    changelogPath: 'CHANGELOG.md',
    outPath: '',
  };

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    const nextVal = () => {
      if (i + 1 >= argv.length) {
        throw new Error(`Missing value for ${arg}`);
      }
      i += 1;
      return argv[i];
    };
    switch (arg) {
      case '--version':
        opts.version = nextVal();
        break;
      case '--tag':
        opts.tag = nextVal();
        break;
      case '--prev-tag':
        opts.prevTag = nextVal();
        break;
      case '--repo':
        opts.repo = nextVal();
        break;
      case '--artifacts-dir':
        opts.artifactsDir = nextVal();
        break;
      case '--whats-new':
        opts.whatsNewPath = nextVal();
        break;
      case '--changelog':
        opts.changelogPath = nextVal();
        break;
      case '--out':
        opts.outPath = nextVal();
        break;
      default:
        throw new Error(`Unknown argument: ${arg}`);
    }
  }

  if (!opts.version) {
    throw new Error('--version is required');
  }
  return opts;
}

function main() {
  const opts = parseCliArgs(process.argv.slice(2));
  const whatsNewSource = fs.existsSync(opts.whatsNewPath)
    ? fs.readFileSync(opts.whatsNewPath, 'utf8')
    : '';
  const changelogSource = fs.existsSync(opts.changelogPath)
    ? fs.readFileSync(opts.changelogPath, 'utf8')
    : '';

  let artifactNames = [];
  if (opts.artifactsDir && fs.existsSync(opts.artifactsDir)) {
    artifactNames = fs
      .readdirSync(opts.artifactsDir, { withFileTypes: true })
      .filter((entry) => entry.isFile())
      .map((entry) => entry.name);
  }

  const markdown = generateReleaseNotes({
    version: opts.version,
    whatsNewSource,
    changelogSource,
    artifactNames,
    repo: opts.repo,
    prevTag: opts.prevTag,
    tag: opts.tag,
  });

  if (opts.outPath) {
    fs.mkdirSync(path.dirname(path.resolve(opts.outPath)), { recursive: true });
    fs.writeFileSync(opts.outPath, markdown, 'utf8');
  } else {
    process.stdout.write(markdown);
  }
}

const isDirectRun =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isDirectRun) {
  main();
}
