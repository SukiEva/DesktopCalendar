import type { FontFamilyId } from '@/types/domain';

export const SYSTEM_DEFAULT_STACK =
  '-apple-system, BlinkMacSystemFont, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Segoe UI", sans-serif';
export const SYSTEM_EDITORIAL_STACK =
  '"New York", "Iowan Old Style", "Songti SC", "STSong", Georgia, serif';

export const DEFAULT_FONT_FAMILY: FontFamilyId = 'system';
export const DEFAULT_FONT_SIZE = 16;
export const MIN_FONT_SIZE = 13;
export const MAX_FONT_SIZE = 19;

function sanitizeFontName(name: string): string {
  return name.trim().replace(/["';{}\\]/g, '');
}

export function buildFontStack(fontFamily: string): string {
  const clean = sanitizeFontName(fontFamily);
  if (!clean || clean === 'system') {
    return SYSTEM_DEFAULT_STACK;
  }
  return `"${clean}", ${SYSTEM_DEFAULT_STACK}`;
}

export function buildEditorialFontStack(fontFamily: string): string {
  const clean = sanitizeFontName(fontFamily);
  if (!clean || clean === 'system') {
    return SYSTEM_EDITORIAL_STACK;
  }
  return `"${clean}", ${SYSTEM_EDITORIAL_STACK}`;
}

export function applyTypography(fontFamily: string, fontSize: number) {
  if (typeof document === 'undefined') return;
  const clamped = Math.min(MAX_FONT_SIZE, Math.max(MIN_FONT_SIZE, Math.round(fontSize)));
  const root = document.documentElement;
  root.style.setProperty('--app-font-family', buildFontStack(fontFamily));
  root.style.setProperty('--app-font-editorial', buildEditorialFontStack(fontFamily));
  root.style.setProperty('--app-font-size', `${clamped}px`);
}
