#!/usr/bin/env node
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const outDir = path.resolve(rootDir, process.argv[2] || '_site');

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

console.log(`Built website bundle at ${path.relative(rootDir, outDir) || '.'}`);
