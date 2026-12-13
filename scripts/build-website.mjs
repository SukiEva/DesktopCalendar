#!/usr/bin/env node
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const outDir = path.resolve(rootDir, process.argv[2] || '_site');

function shortHash(filePath) {
  return createHash('sha256').update(readFileSync(filePath)).digest('hex').slice(0, 8);
}

function bustAssetsInHtml(htmlPath, replacements) {
  if (!existsSync(htmlPath)) return;
  let html = readFileSync(htmlPath, 'utf8');
  for (const [assetRef, targetPath] of replacements) {
    if (!existsSync(targetPath)) continue;
    const hash = shortHash(targetPath);
    html = html.replaceAll(`"${assetRef}"`, `"${assetRef}?v=${hash}"`);
  }
  writeFileSync(htmlPath, html, 'utf8');
}

// 1. Clean and prepare output directory
rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });

// 2. Copy static website shell
cpSync(path.join(rootDir, 'website'), outDir, { recursive: true });

// 3. Copy single-source Markdown documentation into _site/docs/content/
const docsContentDir = path.join(outDir, 'docs', 'content');
mkdirSync(docsContentDir, { recursive: true });

const docsSrcDir = path.join(rootDir, 'docs');
for (const entry of readdirSync(docsSrcDir, { withFileTypes: true })) {
  if (entry.isFile() && entry.name.endsWith('.md')) {
    cpSync(path.join(docsSrcDir, entry.name), path.join(docsContentDir, entry.name));
  }
}

const contextFile = path.join(rootDir, 'CONTEXT.md');
if (existsSync(contextFile)) {
  cpSync(contextFile, path.join(docsContentDir, 'CONTEXT.md'));
}

const adrSrcDir = path.join(docsSrcDir, 'adr');
if (existsSync(adrSrcDir)) {
  cpSync(adrSrcDir, path.join(docsContentDir, 'adr'), { recursive: true });
}

const screenshotsSrcDir = path.join(docsSrcDir, 'screenshots');
if (existsSync(screenshotsSrcDir)) {
  cpSync(screenshotsSrcDir, path.join(docsContentDir, 'screenshots'), { recursive: true });
}

// 4. Append content-hash query strings to CSS/JS assets to prevent stale CDN/browser cache mismatches
bustAssetsInHtml(path.join(outDir, 'index.html'), [
  ['./styles.css', path.join(outDir, 'styles.css')],
  ['./app.js', path.join(outDir, 'app.js')],
]);
bustAssetsInHtml(path.join(outDir, 'docs', 'index.html'), [
  ['../styles.css', path.join(outDir, 'styles.css')],
  ['./docs.css', path.join(outDir, 'docs', 'docs.css')],
  ['./docs.js', path.join(outDir, 'docs', 'docs.js')],
]);

console.log(`Built website bundle at ${path.relative(rootDir, outDir) || '.'}`);
