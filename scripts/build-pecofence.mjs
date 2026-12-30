import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const outDir = path.join(rootDir, 'dist-pecofence');
const pkg = JSON.parse(fs.readFileSync(path.join(rootDir, 'package.json'), 'utf8'));
const version = pkg.version || '0.1.0';

console.log(`[pecofence] Building web plugin bundle v${version}...`);
execFileSync('pnpm', ['exec', 'vite', 'build', '--config', 'vite.pecofence.config.ts'], {
  cwd: rootDir,
  stdio: 'inherit',
  shell: process.platform === 'win32',
});

const manifest = {
  id: 'desktop-calendar',
  version,
  api: 3,
  layer: 'web',
  name: {
    en: 'DesktopCalendar',
    'zh-CN': '桌面日历',
  },
  description: {
    en: 'Full DesktopCalendar calendar, Eisenhower quadrants, and todo workspace inside a PecoFence fence (connects to local DesktopCalendar).',
    'zh-CN': '在 PecoFence 围栏中运行完整的桌面日历、四象限与待办工作区（连接本机桌面日历后台）。',
  },
  author: 'SukiEva',
  minPecoFence: '0.5.6',
  permissions: {
    clipboard: 'write',
    local: {
      loopback: [
        {
          port: 17890,
          app: 'DesktopCalendar',
        },
      ],
    },
  },
  settings: [
    {
      key: 'token',
      type: 'secret',
      label: {
        en: 'DesktopCalendar Access Key',
        'zh-CN': '桌面日历访问密钥',
      },
    },
  ],
};

fs.writeFileSync(
  path.join(outDir, 'plugin.json'),
  `${JSON.stringify(manifest, null, 2)}\n`,
  'utf8',
);

const readme = `# DesktopCalendar (桌面日历) — PecoFence Local Plugin

Run the full DesktopCalendar interface (Calendar, Four Quadrants, Todo List, Sources, and Themes) directly inside a PecoFence desktop fence.

## Setup / 使用步骤

1. Install and run **DesktopCalendar** on Windows.
2. Open DesktopCalendar **Settings › AI & API** and enable **Local Connection** (keep port \`17890\`).
3. (Optional) Enable **Start Silently in System Tray** in **Settings › General** so DesktopCalendar runs quietly in the background while PecoFence hosts the desktop UI.
4. In **PecoFence**, open **Settings › Widgets › Load a local plugin…** and select this \`pecofence-plugin\` folder.
5. Right-click the fence → **Plugin Settings**, paste the **Access Key** from DesktopCalendar, and save.

## Data & Privacy / 数据说明

This plugin only communicates with the DesktopCalendar service running on this computer (\`http://127.0.0.1:17890\`) using your configured Access Key. No data is sent to any external server by this plugin.
`;

fs.writeFileSync(path.join(outDir, 'README.md'), readme, 'utf8');

// Validate output filenames & extensions against PecoFence rules
const allowedExt = new Set([
  '.html',
  '.js',
  '.css',
  '.json',
  '.svg',
  '.png',
  '.jpg',
  '.jpeg',
  '.gif',
  '.webp',
  '.woff2',
  '.md',
]);

function validateDir(dir, relBase = '') {
  const seenLower = new Set();
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const lower = entry.name.toLowerCase();
    if (seenLower.has(lower)) {
      throw new Error(`Case-colliding filename in PecoFence bundle: ${entry.name}`);
    }
    seenLower.add(lower);
    const full = path.join(dir, entry.name);
    const rel = relBase ? `${relBase}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      validateDir(full, rel);
    } else {
      const ext = path.extname(entry.name).toLowerCase();
      if (!allowedExt.has(ext)) {
        throw new Error(`Disallowed file extension in PecoFence bundle: ${rel}`);
      }
      if (entry.name !== 'README.md' && !/^[a-z0-9._-]+$/.test(entry.name)) {
        throw new Error(`Invalid PecoFence filename (must be lowercase): ${rel}`);
      }
    }
  }
}

validateDir(outDir);
console.log(`[pecofence] Ready at ${outDir}`);
