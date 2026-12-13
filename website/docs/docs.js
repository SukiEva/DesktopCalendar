// ==========================================================================
// DesktopCalendar Online Documentation Center
// Zero-dependency GFM Markdown renderer, TOC scroll-spy, and in-site router
// ==========================================================================

const STORAGE_THEME = 'dc_web_theme';
const STORAGE_LANG = 'dc_web_lang';
const REPO_EDIT_BASE = 'https://github.com/SukiEva/DesktopCalendar/blob/main/';

const DOC_GROUPS = [
  {
    id: 'product',
    labelZh: '使用与产品',
    labelEn: 'Product & Guide',
    items: [
      {
        id: 'user-guide',
        titleZh: '用户使用指南',
        titleEn: 'User Guide',
        file: 'content/user-guide.md',
        repoPath: 'docs/user-guide.md',
        shortFile: 'user-guide.md',
      },
      {
        id: 'feature-spec',
        titleZh: '功能特性规格',
        titleEn: 'Feature Spec',
        file: 'content/feature-spec.md',
        repoPath: 'docs/feature-spec.md',
        shortFile: 'feature-spec.md',
      },
      {
        id: 'context',
        titleZh: '领域术语表',
        titleEn: 'Domain Glossary',
        file: 'content/CONTEXT.md',
        repoPath: 'CONTEXT.md',
        shortFile: 'CONTEXT.md',
      },
    ],
  },
  {
    id: 'engineering',
    labelZh: '开发与集成',
    labelEn: 'Development & API',
    items: [
      {
        id: 'development',
        titleZh: '开发文档',
        titleEn: 'Development Guide',
        file: 'content/development.md',
        repoPath: 'docs/development.md',
        shortFile: 'development.md',
      },
      {
        id: 'api-contracts',
        titleZh: '接口契约与 MCP',
        titleEn: 'API Contracts & MCP',
        file: 'content/api-contracts.md',
        repoPath: 'docs/api-contracts.md',
        shortFile: 'api-contracts.md',
      },
      {
        id: 'plugin-development',
        titleZh: '插件开发指南',
        titleEn: 'Plugin Development',
        file: 'content/plugin-development.md',
        repoPath: 'docs/plugin-development.md',
        shortFile: 'plugin-development.md',
      },
      {
        id: 'plugin-system-spec',
        titleZh: '插件架构与接口契约',
        titleEn: 'Plugin System Spec',
        file: 'content/plugin-system-spec.md',
        repoPath: 'docs/plugin-system-spec.md',
        shortFile: 'plugin-system-spec.md',
      },
      {
        id: 'data-model',
        titleZh: '数据模型与 Schema',
        titleEn: 'Data Model & Schema',
        file: 'content/data-model.md',
        repoPath: 'docs/data-model.md',
        shortFile: 'data-model.md',
      },
      {
        id: 'design-system',
        titleZh: '设计语言规范',
        titleEn: 'Design System',
        file: 'content/design-system.md',
        repoPath: 'docs/design-system.md',
        shortFile: 'design-system.md',
      },
    ],
  },
];

// Secondary ADR pages reachable from cross-links inside feature-spec / data-model
const EXTRA_DOCS = {
  'adr/0001-single-todo-entity': {
    id: 'adr/0001-single-todo-entity',
    titleZh: 'ADR-0001 单一 Todo 实体',
    titleEn: 'ADR-0001 Single Todo Entity',
    file: 'content/adr/0001-single-todo-entity.md',
    repoPath: 'docs/adr/0001-single-todo-entity.md',
    groupZh: '架构决策',
    groupEn: 'Architecture Decisions',
  },
  'adr/0002-schedule-shapes-and-time-storage': {
    id: 'adr/0002-schedule-shapes-and-time-storage',
    titleZh: 'ADR-0002 排期形态与时间存储',
    titleEn: 'ADR-0002 Schedule Shapes & Time Storage',
    file: 'content/adr/0002-schedule-shapes-and-time-storage.md',
    repoPath: 'docs/adr/0002-schedule-shapes-and-time-storage.md',
    groupZh: '架构决策',
    groupEn: 'Architecture Decisions',
  },
  'adr/0003-desktop-embedded-window': {
    id: 'adr/0003-desktop-embedded-window',
    titleZh: 'ADR-0003 桌面嵌入窗口机制',
    titleEn: 'ADR-0003 Desktop Embedded Window',
    file: 'content/adr/0003-desktop-embedded-window.md',
    repoPath: 'docs/adr/0003-desktop-embedded-window.md',
    groupZh: '架构决策',
    groupEn: 'Architecture Decisions',
  },
  'adr/0004-external-source-ingestion-architecture': {
    id: 'adr/0004-external-source-ingestion-architecture',
    titleZh: 'ADR-0004 外部来源单向接入架构',
    titleEn: 'ADR-0004 External Source Ingestion',
    file: 'content/adr/0004-external-source-ingestion-architecture.md',
    repoPath: 'docs/adr/0004-external-source-ingestion-architecture.md',
    groupZh: '架构决策',
    groupEn: 'Architecture Decisions',
  },
  'adr/0005-tech-stack-and-rust-core-boundary': {
    id: 'adr/0005-tech-stack-and-rust-core-boundary',
    titleZh: 'ADR-0005 技术栈与 Rust 核心边界',
    titleEn: 'ADR-0005 Tech Stack & Rust Boundary',
    file: 'content/adr/0005-tech-stack-and-rust-core-boundary.md',
    repoPath: 'docs/adr/0005-tech-stack-and-rust-core-boundary.md',
    groupZh: '架构决策',
    groupEn: 'Architecture Decisions',
  },
  'adr/0006-plugin-system-architecture': {
    id: 'adr/0006-plugin-system-architecture',
    titleZh: 'ADR-0006 单向数据源插件系统架构',
    titleEn: 'ADR-0006 Source Plugin System',
    file: 'content/adr/0006-plugin-system-architecture.md',
    repoPath: 'docs/adr/0006-plugin-system-architecture.md',
    groupZh: '架构决策',
    groupEn: 'Architecture Decisions',
  },
  glossary: {
    id: 'glossary',
    titleZh: '插件与领域术语表',
    titleEn: 'Domain & Plugin Glossary',
    file: 'content/glossary.md',
    repoPath: 'docs/glossary.md',
    groupZh: '使用与产品',
    groupEn: 'Product & Guide',
  },
};

const FLAT_DOCS = DOC_GROUPS.flatMap((group) =>
  group.items.map((item) => ({
    ...item,
    groupZh: group.labelZh,
    groupEn: group.labelEn,
  }))
);

const DOC_BY_ID = new Map([
  ...FLAT_DOCS.map((doc) => [doc.id, doc]),
  ...Object.entries(EXTRA_DOCS),
]);

const I18N = {
  'zh-CN': {
    'brand.name': '桌面日历',
    'docs.badge': '文档',
    'nav.home': '返回首页',
    'nav.docs': '文档',
    'nav.download': '下载',
    'docs.sidebarTitle': '文档目录',
    'docs.backHome': '返回官网首页',
    'docs.editOnGithub': '在 GitHub 上编辑此页',
    'docs.onThisPage': '本页目录',
    'docs.loading': '正在加载文档...',
    'docs.noToc': '本页无二级目录',
    'docs.prev': '上一篇',
    'docs.next': '下一篇',
    'docs.copy': '复制',
    'docs.copied': '已复制',
    'docs.loadError': '文档加载失败，请稍后刷新或前往 GitHub 查看源文件。',
    'docs.pageTitleSuffix': '文档中心 — DesktopCalendar（桌面日历）',
  },
  'en-US': {
    'brand.name': 'DesktopCalendar',
    'docs.badge': 'Docs',
    'nav.home': 'Home',
    'nav.docs': 'Docs',
    'nav.download': 'Download',
    'docs.sidebarTitle': 'Documentation',
    'docs.backHome': 'Back to Home',
    'docs.editOnGithub': 'Edit this page on GitHub',
    'docs.onThisPage': 'On This Page',
    'docs.loading': 'Loading document...',
    'docs.noToc': 'No sections on this page',
    'docs.prev': 'Previous',
    'docs.next': 'Next',
    'docs.copy': 'Copy',
    'docs.copied': 'Copied',
    'docs.loadError': 'Failed to load this document. Please reload or view the source on GitHub.',
    'docs.pageTitleSuffix': 'Docs — DesktopCalendar',
  },
};

const state = {
  lang: document.documentElement.lang === 'en-US' ? 'en-US' : 'zh-CN',
  theme: document.documentElement.getAttribute('data-theme') === 'light' ? 'light' : 'dark',
  currentDocId: 'user-guide',
  cache: new Map(),
  tocCleanup: null,
};

function t(key) {
  return (I18N[state.lang] && I18N[state.lang][key]) || I18N['zh-CN'][key] || key;
}

function docTitle(doc) {
  return state.lang === 'en-US' ? doc.titleEn : doc.titleZh;
}

function docGroup(doc) {
  return state.lang === 'en-US' ? doc.groupEn : doc.groupZh;
}

// ==================== Theme & Language ====================
function applyTheme(theme) {
  state.theme = theme === 'light' ? 'light' : 'dark';
  document.documentElement.setAttribute('data-theme', state.theme);
  const meta = document.querySelector('meta[name="theme-color"]');
  if (meta) meta.setAttribute('content', state.theme === 'dark' ? '#09090B' : '#FAF9F6');
  try {
    localStorage.setItem(STORAGE_THEME, state.theme);
  } catch (_) {}
}

function applyLang(lang) {
  state.lang = lang === 'en-US' ? 'en-US' : 'zh-CN';
  document.documentElement.lang = state.lang;
  try {
    localStorage.setItem(STORAGE_LANG, state.lang);
  } catch (_) {}

  document.querySelectorAll('[data-i18n]').forEach((el) => {
    const key = el.getAttribute('data-i18n');
    if (key) el.textContent = t(key);
  });

  document.querySelectorAll('.lang-opt').forEach((el) => {
    el.classList.toggle('is-active', el.getAttribute('data-lang-opt') === state.lang);
  });

  renderSidebar();
  const doc = DOC_BY_ID.get(state.currentDocId);
  if (doc) {
    updateDocChrome(doc);
    renderPager(doc);
    document.querySelectorAll('.doc-code-copy').forEach((btn) => {
      if (!btn.classList.contains('is-copied')) {
        const span = btn.querySelector('span');
        if (span) span.textContent = t('docs.copy');
      }
    });
  }
}

// ==================== Hash Routing ====================
// Supported formats:
//   #user-guide
//   #api-contracts/mcp-tools
//   #adr/0001-single-todo-entity
//   #adr/0001-single-todo-entity/section-id
function parseHash(rawHash) {
  const cleaned = decodeURIComponent((rawHash || '').replace(/^#/, '').trim());
  if (!cleaned) return { docId: 'user-guide', section: '' };

  if (DOC_BY_ID.has(cleaned)) {
    return { docId: cleaned, section: '' };
  }

  // Check if it starts with a known doc id + '/' + section
  for (const id of DOC_BY_ID.keys()) {
    if (cleaned.startsWith(`${id}/`)) {
      return { docId: id, section: cleaned.slice(id.length + 1) };
    }
  }

  // Legacy or bare section anchor on current doc
  if (document.getElementById(cleaned)) {
    return { docId: state.currentDocId, section: cleaned };
  }

  return { docId: 'user-guide', section: '' };
}

function buildHash(docId, section = '') {
  return section ? `#${docId}/${section}` : `#${docId}`;
}

function resolveDocLink(href, currentDoc) {
  if (!href) return null;
  if (/^(https?:|mailto:|tel:)/i.test(href)) return null;

  if (href.startsWith('#')) {
    return {
      docId: currentDoc.id,
      section: slugify(decodeURIComponent(href.slice(1))),
    };
  }

  const [rawPath, rawAnchor = ''] = href.split('#');
  if (!/\.md$/i.test(rawPath)) return null;

  // Normalize path relative to repository root
  const baseDir = currentDoc.repoPath.includes('/')
    ? currentDoc.repoPath.slice(0, currentDoc.repoPath.lastIndexOf('/'))
    : '';
  const segments = (baseDir ? `${baseDir}/${rawPath}` : rawPath).split('/');
  const resolved = [];
  for (const seg of segments) {
    if (!seg || seg === '.') continue;
    if (seg === '..') resolved.pop();
    else resolved.push(seg);
  }
  const normalized = resolved.join('/');

  // Match against known docs
  for (const doc of DOC_BY_ID.values()) {
    if (doc.repoPath.toLowerCase() === normalized.toLowerCase()) {
      return { docId: doc.id, section: rawAnchor ? slugify(decodeURIComponent(rawAnchor)) : '' };
    }
  }

  // Fallback by filename
  const fileName = normalized.split('/').pop()?.toLowerCase();
  for (const doc of DOC_BY_ID.values()) {
    const docFile = doc.repoPath.split('/').pop()?.toLowerCase();
    if (docFile === fileName) {
      return { docId: doc.id, section: rawAnchor ? slugify(decodeURIComponent(rawAnchor)) : '' };
    }
  }

  return null;
}

function resolveImageSrc(src, currentDoc) {
  if (!src || /^(https?:|data:|\/)/i.test(src)) return src;
  const cleaned = src.replace(/^\.\//, '');
  if (cleaned.startsWith('docs/')) {
    return `./content/${cleaned.slice(5)}`;
  }
  if (currentDoc.repoPath.startsWith('docs/adr/')) {
    return `./content/adr/${cleaned}`;
  }
  return `./content/${cleaned}`;
}

// ==================== Markdown Renderer (GFM) ====================
function escapeHtml(str) {
  return String(str)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function slugify(text) {
  return String(text)
    .replace(/<[^>]+>/g, '')
    .replace(/[`*_~[\]()]/g, '')
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .replace(/\s+/g, '-')
    .replace(/-+/g, '-')
    .replace(/^-|-$/g, '') || 'section';
}

function highlightCode(code, lang) {
  const escaped = escapeHtml(code);
  const l = (lang || '').toLowerCase();
  if (!l || l === 'text' || l === 'plaintext') return escaped;

  if (l === 'json' || l === 'jsonc') {
    return escaped
      .replace(/(&quot;(?:\\.|[^&])*?&quot;)(\s*:)/g, '<span class="tok-key">$1</span>$2')
      .replace(/(:\s*)(&quot;(?:\\.|[^&])*?&quot;)/g, '$1<span class="tok-str">$2</span>')
      .replace(/\b(true|false|null)\b/g, '<span class="tok-kw">$1</span>')
      .replace(/(:\s*)(-?\d+(?:\.\d+)?)/g, '$1<span class="tok-num">$2</span>');
  }

  if (l === 'bash' || l === 'sh' || l === 'shell' || l === 'zsh' || l === 'powershell') {
    return escaped
      .replace(/(^|\n)(\s*#[^\n]*)/g, '$1<span class="tok-com">$2</span>')
      .replace(/(&quot;(?:\\.|[^&])*?&quot;|&#39;[^&#]*?&#39;|'[^']*?')/g, '<span class="tok-str">$1</span>')
      .replace(/(^|\n)(\s*)(curl|git|pnpm|npm|cargo|claude|node|gh|cd|cp|mkdir|chmod)\b/g, '$1$2<span class="tok-kw">$3</span>');
  }

  if (l === 'sql') {
    return escaped
      .replace(/(--[^\n]*)/g, '<span class="tok-com">$1</span>')
      .replace(/('[^']*')/g, '<span class="tok-str">$1</span>')
      .replace(
        /\b(SELECT|FROM|WHERE|INSERT|INTO|VALUES|UPDATE|SET|DELETE|CREATE|TABLE|INDEX|IF|NOT|EXISTS|PRIMARY|KEY|FOREIGN|REFERENCES|ON|CHECK|IN|DEFAULT|NULL|INTEGER|TEXT|REAL|BLOB|PRAGMA|BEGIN|COMMIT|ALTER|DROP|RENAME|TO|AND|OR|ORDER|BY|ASC|DESC|LIMIT)\b/gi,
        '<span class="tok-kw">$1</span>'
      );
  }

  if (['ts', 'typescript', 'js', 'javascript', 'rust', 'rs', 'http'].includes(l)) {
    return escaped
      .replace(/(\/\/[^\n]*)/g, '<span class="tok-com">$1</span>')
      .replace(/(&quot;(?:\\.|[^&])*?&quot;|'[^']*')/g, '<span class="tok-str">$1</span>')
      .replace(
        /\b(const|let|var|function|async|await|return|export|import|from|type|interface|pub|fn|struct|enum|impl|match|use|mod|GET|POST|PUT|PATCH|DELETE|HTTP\/1\.1|HTTP\/2)\b/g,
        '<span class="tok-kw">$1</span>'
      );
  }

  return escaped;
}

function renderInline(text, currentDoc) {
  const codeSpans = [];
  let s = String(text).replace(/`([^`\n]+)`/g, (_, code) => {
    const idx = codeSpans.length;
    codeSpans.push(`<code>${escapeHtml(code)}</code>`);
    return `\u0000CODE${idx}\u0000`;
  });

  s = escapeHtml(s);

  // Images: ![alt](src)
  s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+&quot;([^&]*)&quot;)?\)/g, (_, alt, src, title) => {
    const resolved = resolveImageSrc(src, currentDoc);
    const titleAttr = title ? ` title="${title}"` : '';
    return `<img src="${escapeHtml(resolved)}" alt="${alt}" loading="lazy"${titleAttr} />`;
  });

  // Links: [text](href)
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)(?:\s+&quot;([^&]*)&quot;)?\)/g, (_, label, href, title) => {
    const decodedHref = href.replace(/&amp;/g, '&');
    const titleAttr = title ? ` title="${title}"` : '';
    const internal = resolveDocLink(decodedHref, currentDoc);
    if (internal) {
      const targetHash = buildHash(internal.docId, internal.section);
      return `<a href="${escapeHtml(targetHash)}" data-doc-link="true"${titleAttr}>${label}</a>`;
    }
    const isExternal = /^https?:/i.test(decodedHref);
    const targetAttr = isExternal ? ' target="_blank" rel="noopener noreferrer"' : '';
    return `<a href="${escapeHtml(decodedHref)}"${targetAttr}${titleAttr}>${label}</a>`;
  });

  // Autolinks: <https://...>
  s = s.replace(/&lt;(https?:\/\/[^&\s]+)&gt;/g, '<a href="$1" target="_blank" rel="noopener noreferrer">$1</a>');

  // Bold, Italic, Strikethrough
  s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
  s = s.replace(/__([^_]+)__/g, '<strong>$1</strong>');
  s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>');
  s = s.replace(/(^|[^*])\*([^*\n]+)\*(?!\*)/g, '$1<em>$2</em>');

  // Restore inline code spans
  s = s.replace(/\u0000CODE(\d+)\u0000/g, (_, idx) => codeSpans[Number(idx)]);
  return s;
}

function splitTableRow(line) {
  const trimmed = line.trim().replace(/^\|/, '').replace(/\|$/, '');
  const cells = [];
  let cur = '';
  let escaped = false;
  for (let i = 0; i < trimmed.length; i += 1) {
    const ch = trimmed[i];
    if (escaped) {
      cur += ch;
      escaped = false;
    } else if (ch === '\\') {
      escaped = true;
    } else if (ch === '|') {
      cells.push(cur.trim());
      cur = '';
    } else {
      cur += ch;
    }
  }
  cells.push(cur.trim());
  return cells;
}

function isTableSeparator(line) {
  if (!line || !line.includes('|')) return false;
  const cells = splitTableRow(line);
  return cells.length > 0 && cells.every((c) => /^:?-{3,}:?$/.test(c.replace(/\s+/g, '')));
}

function parseMarkdown(md, currentDoc) {
  const lines = md.replace(/\r\n?/g, '\n').split('\n');
  const html = [];
  const headings = [];
  const slugCounts = new Map();

  let i = 0;
  const n = lines.length;

  function uniqueSlug(raw) {
    const base = slugify(raw);
    const count = slugCounts.get(base) || 0;
    slugCounts.set(base, count + 1);
    return count === 0 ? base : `${base}-${count}`;
  }

  function isBlockStart(line, nextLine) {
    if (!line.trim()) return true;
    if (/^ {0,3}(```|~~~)/.test(line)) return true;
    if (/^ {0,3}#{1,6}\s+/.test(line)) return true;
    if (/^ {0,3}>\s?/.test(line)) return true;
    if (/^ {0,3}([-*_])(?:\s*\1){2,}\s*$/.test(line)) return true;
    if (/^ {0,3}(?:[-*+]|\d+\.)\s+/.test(line)) return true;
    if (line.includes('|') && nextLine && isTableSeparator(nextLine)) return true;
    return false;
  }

  while (i < n) {
    const line = lines[i];

    // Blank line
    if (!line.trim()) {
      i += 1;
      continue;
    }

    // Fenced code block
    const fenceMatch = line.match(/^ {0,3}(`{3,}|~{3,})\s*([^\s`]*)/);
    if (fenceMatch) {
      const fence = fenceMatch[1];
      const lang = fenceMatch[2] || '';
      const codeLines = [];
      i += 1;
      while (i < n && !lines[i].match(new RegExp(`^ {0,3}${fence[0]}{${fence.length},}\\s*$`))) {
        codeLines.push(lines[i]);
        i += 1;
      }
      if (i < n) i += 1;

      const rawCode = codeLines.join('\n');
      const highlighted = highlightCode(rawCode, lang);
      const displayLang = lang || 'text';
      html.push(
        `<div class="doc-code-block">` +
          `<div class="doc-code-head">` +
            `<span class="doc-code-lang">${escapeHtml(displayLang)}</span>` +
            `<button type="button" class="doc-code-copy" data-copy-code="true">` +
              `<svg class="icon-svg-xs" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2"></rect><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path></svg>` +
              `<span>${escapeHtml(t('docs.copy'))}</span>` +
            `</button>` +
          `</div>` +
          `<pre><code>${highlighted}</code></pre>` +
        `</div>`
      );
      continue;
    }

    // ATX Heading
    const headingMatch = line.match(/^ {0,3}(#{1,6})\s+(.+?)\s*#*\s*$/);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const rawText = headingMatch[2];
      const id = uniqueSlug(rawText);
      const rendered = renderInline(rawText, currentDoc);
      if (level === 2 || level === 3) {
        headings.push({ level, id, text: rawText.replace(/[`*_~]/g, '').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1') });
      }
      const anchor = level >= 2
        ? `<a class="doc-anchor" href="${escapeHtml(buildHash(currentDoc.id, id))}" aria-label="Link to section">#</a>`
        : '';
      html.push(`<h${level} id="${escapeHtml(id)}" class="doc-heading">${anchor}${rendered}</h${level}>`);
      i += 1;
      continue;
    }

    // Horizontal rule
    if (/^ {0,3}([-*_])(?:\s*\1){2,}\s*$/.test(line)) {
      html.push('<hr />');
      i += 1;
      continue;
    }

    // Blockquote / GitHub Alert
    if (/^ {0,3}>\s?/.test(line)) {
      const quoteLines = [];
      while (i < n && /^ {0,3}>\s?/.test(lines[i])) {
        quoteLines.push(lines[i].replace(/^ {0,3}>\s?/, ''));
        i += 1;
      }
      const alertMatch = quoteLines[0]?.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]$/i);
      if (alertMatch) {
        const kind = alertMatch[1].toLowerCase();
        const bodyMd = quoteLines.slice(1).join('\n');
        const bodyHtml = parseMarkdown(bodyMd, currentDoc).html;
        html.push(
          `<blockquote class="doc-callout doc-callout-${kind}">` +
            `<div class="doc-callout-title">${alertMatch[1].toUpperCase()}</div>` +
            `${bodyHtml}` +
          `</blockquote>`
        );
      } else {
        const bodyHtml = parseMarkdown(quoteLines.join('\n'), currentDoc).html;
        html.push(`<blockquote>${bodyHtml}</blockquote>`);
      }
      continue;
    }

    // GFM Table
    if (line.includes('|') && i + 1 < n && isTableSeparator(lines[i + 1])) {
      const headerCells = splitTableRow(line);
      const alignCells = splitTableRow(lines[i + 1]).map((c) => {
        const tCell = c.trim();
        if (tCell.startsWith(':') && tCell.endsWith(':')) return 'center';
        if (tCell.endsWith(':')) return 'right';
        return 'left';
      });
      i += 2;
      const rows = [];
      while (i < n && lines[i].trim() && lines[i].includes('|')) {
        rows.push(splitTableRow(lines[i]));
        i += 1;
      }
      const thead = headerCells
        .map((cell, idx) => `<th style="text-align:${alignCells[idx] || 'left'}">${renderInline(cell, currentDoc)}</th>`)
        .join('');
      const tbody = rows
        .map(
          (row) =>
            `<tr>${headerCells
              .map((_, idx) => `<td style="text-align:${alignCells[idx] || 'left'}">${renderInline(row[idx] || '', currentDoc)}</td>`)
              .join('')}</tr>`
        )
        .join('');
      html.push(`<div class="doc-table-wrap"><table><thead><tr>${thead}</tr></thead><tbody>${tbody}</tbody></table></div>`);
      continue;
    }

    // Unordered or Ordered List
    const listMatch = line.match(/^( *)([-*+]|\d+\.)\s+(.*)$/);
    if (listMatch) {
      const isOrdered = /\d+\./.test(listMatch[2]);
      const baseIndent = listMatch[1].length;
      const tag = isOrdered ? 'ol' : 'ul';
      const items = [];

      while (i < n) {
        const m = lines[i].match(/^( *)([-*+]|\d+\.)\s+(.*)$/);
        if (!m) break;
        const itemOrdered = /\d+\./.test(m[2]);
        const indent = m[1].length;
        if (indent < baseIndent) break;
        if (indent === baseIndent && itemOrdered !== isOrdered) break;

        if (indent > baseIndent && items.length > 0) {
          // Nested sub-list: attach to previous item
          const subLines = [];
          while (i < n) {
            const subLine = lines[i];
            if (!subLine.trim()) {
              subLines.push('');
              i += 1;
              continue;
            }
            const leading = subLine.match(/^ */)[0].length;
            if (leading > baseIndent) {
              subLines.push(subLine.slice(Math.min(leading, baseIndent + 2)));
              i += 1;
            } else {
              break;
            }
          }
          items[items.length - 1].subMd += `\n${subLines.join('\n')}`;
          continue;
        }

        const itemLines = [m[3]];
        i += 1;
        while (i < n && lines[i].trim() && !/^( *)([-*+]|\d+\.)\s+/.test(lines[i]) && !isBlockStart(lines[i], lines[i + 1])) {
          itemLines.push(lines[i].trim());
          i += 1;
        }
        items.push({ text: itemLines.join(' '), subMd: '' });
      }

      const itemsHtml = items
        .map((item) => {
          const taskMatch = item.text.match(/^\[([ xX])\]\s+(.*)$/);
          const subHtml = item.subMd.trim() ? parseMarkdown(item.subMd, currentDoc).html : '';
          if (taskMatch) {
            const checked = taskMatch[1].toLowerCase() === 'x';
            return `<li class="task-item"><span class="task-checkbox${checked ? ' is-checked' : ''}">${checked ? '✓' : ''}</span><span>${renderInline(taskMatch[2], currentDoc)}${subHtml}</span></li>`;
          }
          return `<li>${renderInline(item.text, currentDoc)}${subHtml}</li>`;
        })
        .join('');

      html.push(`<${tag}>${itemsHtml}</${tag}>`);
      continue;
    }

    // Paragraph
    const paraLines = [line.trim()];
    i += 1;
    while (i < n && !isBlockStart(lines[i], lines[i + 1])) {
      paraLines.push(lines[i].trim());
      i += 1;
    }
    html.push(`<p>${renderInline(paraLines.join(' '), currentDoc)}</p>`);
  }

  return { html: html.join('\n'), headings };
}

// ==================== UI Rendering ====================
function renderSidebar() {
  const navEl = document.getElementById('docs-nav');
  if (!navEl) return;

  navEl.innerHTML = DOC_GROUPS.map((group) => {
    const groupTitle = state.lang === 'en-US' ? group.labelEn : group.labelZh;
    const linksHtml = group.items
      .map((item) => {
        const active = item.id === state.currentDocId ? ' is-active' : '';
        return (
          `<li>` +
            `<a href="#${escapeHtml(item.id)}" class="docs-nav-link${active}" data-doc-id="${escapeHtml(item.id)}" title="${escapeHtml(item.shortFile)}">` +
              `<span>${escapeHtml(docTitle(item))}</span>` +
            `</a>` +
          `</li>`
        );
      })
      .join('');

    return (
      `<div class="docs-nav-group">` +
        `<div class="docs-nav-group-title">${escapeHtml(groupTitle)}</div>` +
        `<ul class="docs-nav-list">${linksHtml}</ul>` +
      `</div>`
    );
  }).join('');
}

function updateDocChrome(doc) {
  const title = docTitle(doc);
  document.title = `${title} — ${t('docs.pageTitleSuffix')}`;

  const groupEl = document.getElementById('docs-breadcrumb-group');
  const titleEl = document.getElementById('docs-breadcrumb-title');
  if (groupEl) groupEl.textContent = docGroup(doc);
  if (titleEl) titleEl.textContent = title;

  const editUrl = `${REPO_EDIT_BASE}${doc.repoPath}`;
  const editTop = document.getElementById('docs-edit-top');
  const editBottom = document.getElementById('docs-edit-bottom');
  if (editTop) editTop.href = editUrl;
  if (editBottom) editBottom.href = editUrl;

  const sourceEl = document.getElementById('doc-source-file');
  if (sourceEl) sourceEl.textContent = doc.repoPath;

  document.querySelectorAll('.docs-nav-link').forEach((link) => {
    link.classList.toggle('is-active', link.getAttribute('data-doc-id') === doc.id);
  });
}

function renderPager(doc) {
  const pagerEl = document.getElementById('doc-pager');
  if (!pagerEl) return;

  const idx = FLAT_DOCS.findIndex((item) => item.id === doc.id);
  if (idx === -1) {
    pagerEl.innerHTML = '';
    return;
  }

  const prev = idx > 0 ? FLAT_DOCS[idx - 1] : null;
  const next = idx < FLAT_DOCS.length - 1 ? FLAT_DOCS[idx + 1] : null;

  const prevHtml = prev
    ? `<a href="#${escapeHtml(prev.id)}" class="doc-pager-card is-prev">` +
        `<span class="doc-pager-label">← ${escapeHtml(t('docs.prev'))}</span>` +
        `<span class="doc-pager-title">${escapeHtml(docTitle(prev))}</span>` +
      `</a>`
    : '<div></div>';

  const nextHtml = next
    ? `<a href="#${escapeHtml(next.id)}" class="doc-pager-card is-next">` +
        `<span class="doc-pager-label">${escapeHtml(t('docs.next'))} →</span>` +
        `<span class="doc-pager-title">${escapeHtml(docTitle(next))}</span>` +
      `</a>`
    : '<div></div>';

  pagerEl.innerHTML = prevHtml + nextHtml;
}

function renderToc(headings, doc) {
  const listEl = document.getElementById('docs-toc-list');
  if (!listEl) return;

  if (state.tocCleanup) {
    state.tocCleanup();
    state.tocCleanup = null;
  }

  if (!headings.length) {
    listEl.innerHTML = `<li class="docs-toc-empty">${escapeHtml(t('docs.noToc'))}</li>`;
    return;
  }

  listEl.innerHTML = headings
    .map(
      (h) =>
        `<li>` +
          `<a href="${escapeHtml(buildHash(doc.id, h.id))}" class="docs-toc-link is-level-${h.level}" data-toc-id="${escapeHtml(h.id)}">` +
            `${escapeHtml(h.text)}` +
          `</a>` +
        `</li>`
    )
    .join('');

  const tocLinks = Array.from(listEl.querySelectorAll('.docs-toc-link'));
  const headingEls = headings.map((h) => document.getElementById(h.id)).filter(Boolean);

  function setActive(id) {
    tocLinks.forEach((link) => {
      link.classList.toggle('is-active', link.getAttribute('data-toc-id') === id);
    });
  }

  function onScroll() {
    const offset = 110;
    let activeId = headingEls[0]?.id || '';
    for (const el of headingEls) {
      if (el.getBoundingClientRect().top <= offset) {
        activeId = el.id;
      } else {
        break;
      }
    }
    if (activeId) setActive(activeId);
  }

  window.addEventListener('scroll', onScroll, { passive: true });
  onScroll();
  state.tocCleanup = () => window.removeEventListener('scroll', onScroll);
}

function bindCopyButtons(container) {
  container.querySelectorAll('.doc-code-copy').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const codeEl = btn.closest('.doc-code-block')?.querySelector('pre code');
      if (!codeEl) return;
      const text = codeEl.textContent || '';
      try {
        await navigator.clipboard.writeText(text);
      } catch (_) {
        const ta = document.createElement('textarea');
        ta.value = text;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        document.execCommand('copy');
        document.body.removeChild(ta);
      }
      const label = btn.querySelector('span');
      btn.classList.add('is-copied');
      if (label) label.textContent = t('docs.copied');
      window.setTimeout(() => {
        btn.classList.remove('is-copied');
        if (label) label.textContent = t('docs.copy');
      }, 1800);
    });
  });
}

// ==================== Document Loading ====================
async function fetchMarkdown(doc) {
  if (state.cache.has(doc.id)) return state.cache.get(doc.id);

  // Primary path: ./content/<file> (assembled by build-website.mjs & GitHub Pages)
  // Fallback path for direct local preview inside repo root: ../../<repoPath>
  const candidates = [`./${doc.file}`, `../../${doc.repoPath}`];
  let lastErr = null;
  for (const url of candidates) {
    try {
      const res = await fetch(url);
      if (res.ok) {
        const text = await res.text();
        state.cache.set(doc.id, text);
        return text;
      }
      lastErr = new Error(`HTTP ${res.status}`);
    } catch (err) {
      lastErr = err;
    }
  }
  throw lastErr || new Error('Failed to load markdown');
}

async function loadDocument(docId, section = '') {
  const doc = DOC_BY_ID.get(docId) || DOC_BY_ID.get('user-guide');
  const isSameDoc = state.currentDocId === doc.id && document.getElementById('doc-content')?.dataset.loadedDoc === doc.id;
  state.currentDocId = doc.id;

  updateDocChrome(doc);
  renderPager(doc);
  closeDrawer();

  const contentEl = document.getElementById('doc-content');
  if (!contentEl) return;

  if (!isSameDoc) {
    contentEl.innerHTML = `<div class="doc-loading">${escapeHtml(t('docs.loading'))}</div>`;
    try {
      const md = await fetchMarkdown(doc);
      const { html, headings } = parseMarkdown(md, doc);
      contentEl.innerHTML = html;
      contentEl.dataset.loadedDoc = doc.id;
      bindCopyButtons(contentEl);
      renderToc(headings, doc);
    } catch (_) {
      contentEl.innerHTML = `<div class="doc-error">${escapeHtml(t('docs.loadError'))}</div>`;
      contentEl.dataset.loadedDoc = '';
      renderToc([], doc);
      return;
    }
  }

  if (section) {
    const target = document.getElementById(section);
    if (target) {
      target.scrollIntoView({ behavior: 'smooth', block: 'start' });
      return;
    }
  }

  if (!isSameDoc) {
    window.scrollTo({ top: 0, behavior: 'auto' });
  }
}

// ==================== Mobile Drawer ====================
function openDrawer() {
  const sidebar = document.getElementById('docs-sidebar');
  const backdrop = document.getElementById('docs-backdrop');
  const btn = document.getElementById('docs-drawer-btn');
  if (sidebar) sidebar.classList.add('is-open');
  if (backdrop) backdrop.hidden = false;
  if (btn) btn.setAttribute('aria-expanded', 'true');
}

function closeDrawer() {
  const sidebar = document.getElementById('docs-sidebar');
  const backdrop = document.getElementById('docs-backdrop');
  const btn = document.getElementById('docs-drawer-btn');
  if (sidebar) sidebar.classList.remove('is-open');
  if (backdrop) backdrop.hidden = true;
  if (btn) btn.setAttribute('aria-expanded', 'false');
}

// ==================== Init ====================
function init() {
  applyTheme(state.theme);
  applyLang(state.lang);

  document.getElementById('theme-toggle')?.addEventListener('click', () => {
    applyTheme(state.theme === 'dark' ? 'light' : 'dark');
  });

  document.getElementById('lang-toggle')?.addEventListener('click', () => {
    applyLang(state.lang === 'zh-CN' ? 'en-US' : 'zh-CN');
  });

  document.getElementById('docs-drawer-btn')?.addEventListener('click', () => {
    const sidebar = document.getElementById('docs-sidebar');
    if (sidebar?.classList.contains('is-open')) closeDrawer();
    else openDrawer();
  });

  document.getElementById('docs-drawer-close')?.addEventListener('click', closeDrawer);
  document.getElementById('docs-backdrop')?.addEventListener('click', closeDrawer);

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closeDrawer();
  });

  window.addEventListener('hashchange', () => {
    const { docId, section } = parseHash(window.location.hash);
    loadDocument(docId, section);
  });

  const initial = parseHash(window.location.hash);
  if (!window.location.hash) {
    history.replaceState(null, '', `#${initial.docId}`);
  }
  loadDocument(initial.docId, initial.section);
}

init();
