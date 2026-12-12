export interface ThemePreset {
  id: string;
  name: string;
  nameEn: string;
  group: 'light' | 'dark';
  preview: {
    bg: string;
    card: string;
    accent: string;
    secondary: string;
  };
  vars: Record<string, string>;
}

interface PaletteSeed {
  id: string;
  name: string;
  nameEn: string;
  group: 'light' | 'dark';
  bgRgb: string;
  bgHex: string;
  surface: string;
  surfaceSoft: string;
  surfaceSubtle: string;
  surfaceMuted: string;
  recessed: string;
  border: string;
  borderStrong: string;
  borderGrid: string;
  ink: string;
  inkStrong: string;
  inkSecondary: string;
  inkMuted: string;
  inkFaint: string;
  accent: string;
  accentHover: string;
  accentInk: string;
  accentSoft: string;
  accentBorder: string;
  sage: string;
  sageInk: string;
  sageSoft: string;
  sageBorder: string;
  ochre: string;
  ochreInk: string;
  ochreSoft: string;
  q1Bg: string;
  q1Border: string;
  q2Bg: string;
  q2Border: string;
  q3Bg: string;
  q3Border: string;
  q4Bg: string;
  q4Border: string;
  todayBg: string;
}

function alphaMix(color: string, floorPct = 0): string {
  if (floorPct <= 0) {
    return `color-mix(in srgb, ${color} calc(var(--bg-alpha, 0.94) * 100%), transparent)`;
  }
  const scale = 100 - floorPct;
  return `color-mix(in srgb, ${color} calc(var(--bg-alpha, 0.94) * ${scale}% + ${floorPct}%), transparent)`;
}

function contrastBoost(baseColor: string, strongInk: string, strengthPct: number): string {
  return `color-mix(in srgb, ${strongInk} calc((1 - var(--bg-alpha, 0.94)) * ${strengthPct}%), ${baseColor})`;
}

function makePreset(s: PaletteSeed): ThemePreset {
  const isDark = s.group === 'dark';
  return {
    id: s.id,
    name: s.name,
    nameEn: s.nameEn,
    group: s.group,
    preview: {
      bg: s.bgHex,
      card: s.surface,
      accent: s.accent,
      secondary: s.sage,
    },
    vars: {
      '--bg-rgb': s.bgRgb,
      '--surface': s.surface,
      '--surface-soft': alphaMix(s.surfaceSoft, 14),
      '--surface-subtle': s.surfaceSubtle,
      '--surface-muted': alphaMix(s.surfaceMuted, 8),
      '--recessed': alphaMix(s.recessed, 28),
      '--border': s.border,
      '--border-strong': s.borderStrong,
      '--border-grid': s.borderGrid,
      '--ink': s.ink,
      '--ink-strong': s.inkStrong,
      '--ink-secondary': contrastBoost(s.inkSecondary, s.inkStrong, 55),
      '--ink-muted': contrastBoost(s.inkMuted, s.inkStrong, 75),
      '--ink-faint': contrastBoost(s.inkFaint, s.inkStrong, 65),
      '--accent': s.accent,
      '--accent-hover': s.accentHover,
      '--accent-ink': contrastBoost(s.accentInk, s.inkStrong, 20),
      '--accent-soft': s.accentSoft,
      '--accent-border': s.accentBorder,
      '--sage': s.sage,
      '--sage-ink': contrastBoost(s.sageInk, s.inkStrong, 20),
      '--sage-soft': s.sageSoft,
      '--sage-border': s.sageBorder,
      '--ochre': s.ochre,
      '--ochre-ink': contrastBoost(s.ochreInk, s.inkStrong, 20),
      '--ochre-soft': s.ochreSoft,
      '--q1-bg': alphaMix(s.q1Bg, 10),
      '--q1-border': s.q1Border,
      '--q2-bg': alphaMix(s.q2Bg, 10),
      '--q2-border': s.q2Border,
      '--q3-bg': alphaMix(s.q3Bg, 10),
      '--q3-border': s.q3Border,
      '--q4-bg': alphaMix(s.q4Bg, 10),
      '--q4-border': s.q4Border,
      '--today-bg': alphaMix(s.todayBg, 16),
      '--glass-text-shadow': isDark
        ? '0 1px 4px rgba(0, 0, 0, 0.72)'
        : '0 1px 4px rgba(255, 255, 255, 0.72)',
      '--overlay-bg': isDark ? 'rgba(8, 9, 12, 0.64)' : 'rgba(24, 24, 27, 0.34)',
      '--shadow-window': isDark
        ? '0 20px 55px rgba(0, 0, 0, 0.52)'
        : '0 18px 50px rgba(24, 24, 27, 0.14)',
    },
  };
}

export const THEME_PRESETS: ThemePreset[] = [
  // ==================== Light Themes (6) ====================

  // 1. Claude Light
  makePreset({
    id: 'claude-light',
    name: 'Claude 暖白',
    nameEn: 'Claude Warm',
    group: 'light',
    bgRgb: '247, 245, 240',
    bgHex: '#F7F5F0',
    surface: '#FFFFFF',
    surfaceSoft: 'rgba(255, 255, 255, 0.88)',
    surfaceSubtle: '#FAF9F5',
    surfaceMuted: 'rgba(242, 239, 232, 0.65)',
    recessed: '#ECE8DF',
    border: '#E7E3D9',
    borderStrong: '#DFDBD0',
    borderGrid: '#F0EDE6',
    ink: '#24221F',
    inkStrong: '#1F1E1C',
    inkSecondary: '#57534C',
    inkMuted: '#8C877E',
    inkFaint: '#A9A398',
    accent: '#D97757',
    accentHover: '#C56444',
    accentInk: '#B85838',
    accentSoft: 'rgba(217, 119, 87, 0.14)',
    accentBorder: 'rgba(217, 119, 87, 0.45)',
    sage: '#5B8A72',
    sageInk: '#355D49',
    sageSoft: 'rgba(91, 138, 114, 0.15)',
    sageBorder: 'rgba(91, 138, 114, 0.35)',
    ochre: '#C48A3A',
    ochreInk: '#996822',
    ochreSoft: 'rgba(196, 138, 58, 0.14)',
    q1Bg: 'rgba(253, 248, 245, 0.92)',
    q1Border: '#E6C9BC',
    q2Bg: 'rgba(247, 250, 248, 0.92)',
    q2Border: '#CFE0D6',
    q3Bg: 'rgba(253, 251, 246, 0.92)',
    q3Border: '#E8D8BC',
    q4Bg: 'rgba(250, 249, 245, 0.92)',
    q4Border: '#E5E1D8',
    todayBg: 'rgba(253, 246, 242, 0.95)',
  }),

  // 2. Codex Light (OpenAI)
  makePreset({
    id: 'codex-light',
    name: 'Codex 极简白',
    nameEn: 'Codex Light',
    group: 'light',
    bgRgb: '247, 247, 248',
    bgHex: '#F7F7F8',
    surface: '#FFFFFF',
    surfaceSoft: 'rgba(255, 255, 255, 0.92)',
    surfaceSubtle: '#FAFAFA',
    surfaceMuted: 'rgba(238, 238, 240, 0.72)',
    recessed: '#ECECEE',
    border: '#E3E3E6',
    borderStrong: '#D4D4D8',
    borderGrid: '#EFEFF1',
    ink: '#18181B',
    inkStrong: '#0D0D0D',
    inkSecondary: '#52525B',
    inkMuted: '#71717A',
    inkFaint: '#A1A1AA',
    accent: '#10A37F',
    accentHover: '#0D8A6B',
    accentInk: '#0D8A6B',
    accentSoft: 'rgba(16, 163, 127, 0.12)',
    accentBorder: 'rgba(16, 163, 127, 0.4)',
    sage: '#2563EB',
    sageInk: '#1D4ED8',
    sageSoft: 'rgba(37, 99, 235, 0.11)',
    sageBorder: 'rgba(37, 99, 235, 0.34)',
    ochre: '#D97706',
    ochreInk: '#B45309',
    ochreSoft: 'rgba(217, 119, 6, 0.12)',
    q1Bg: 'rgba(254, 247, 246, 0.92)',
    q1Border: '#F2CFC9',
    q2Bg: 'rgba(242, 251, 248, 0.92)',
    q2Border: '#BFE8DB',
    q3Bg: 'rgba(254, 250, 240, 0.92)',
    q3Border: '#EFE0B6',
    q4Bg: 'rgba(247, 247, 248, 0.92)',
    q4Border: '#E3E3E6',
    todayBg: 'rgba(16, 163, 127, 0.08)',
  }),

  // 3. GitHub Light
  makePreset({
    id: 'github-light',
    name: 'GitHub 浅色',
    nameEn: 'GitHub Light',
    group: 'light',
    bgRgb: '246, 248, 250',
    bgHex: '#F6F8FA',
    surface: '#FFFFFF',
    surfaceSoft: 'rgba(255, 255, 255, 0.92)',
    surfaceSubtle: '#F6F8FA',
    surfaceMuted: 'rgba(234, 238, 242, 0.65)',
    recessed: '#EAEEF2',
    border: '#D8DEE4',
    borderStrong: '#D0D7DE',
    borderGrid: '#EAEEF2',
    ink: '#1F2328',
    inkStrong: '#0D1117',
    inkSecondary: '#59636E',
    inkMuted: '#656D76',
    inkFaint: '#8C959F',
    accent: '#0969DA',
    accentHover: '#0550AE',
    accentInk: '#0969DA',
    accentSoft: 'rgba(9, 105, 218, 0.11)',
    accentBorder: 'rgba(9, 105, 218, 0.4)',
    sage: '#1A7F37',
    sageInk: '#116329',
    sageSoft: 'rgba(26, 127, 55, 0.12)',
    sageBorder: 'rgba(26, 127, 55, 0.35)',
    ochre: '#9A6700',
    ochreInk: '#7D4E00',
    ochreSoft: 'rgba(154, 103, 0, 0.12)',
    q1Bg: 'rgba(255, 245, 245, 0.9)',
    q1Border: '#F3D0D0',
    q2Bg: 'rgba(240, 247, 255, 0.9)',
    q2Border: '#C8DFF8',
    q3Bg: 'rgba(255, 250, 235, 0.9)',
    q3Border: '#EDD8A2',
    q4Bg: 'rgba(246, 248, 250, 0.92)',
    q4Border: '#D8DEE4',
    todayBg: 'rgba(221, 244, 255, 0.5)',
  }),

  // 4. Cursor Light
  makePreset({
    id: 'cursor-light',
    name: 'Cursor 浅色',
    nameEn: 'Cursor Light',
    group: 'light',
    bgRgb: '245, 246, 250',
    bgHex: '#F5F6FA',
    surface: '#FFFFFF',
    surfaceSoft: 'rgba(255, 255, 255, 0.92)',
    surfaceSubtle: '#F8F9FC',
    surfaceMuted: 'rgba(235, 238, 247, 0.72)',
    recessed: '#EAECEF',
    border: '#DFE3EC',
    borderStrong: '#CDD3E0',
    borderGrid: '#ECEFF5',
    ink: '#1E222B',
    inkStrong: '#10131A',
    inkSecondary: '#525A6B',
    inkMuted: '#737C8F',
    inkFaint: '#99A1B3',
    accent: '#4F46E5',
    accentHover: '#4338CA',
    accentInk: '#4338CA',
    accentSoft: 'rgba(79, 70, 229, 0.11)',
    accentBorder: 'rgba(79, 70, 229, 0.4)',
    sage: '#0D9488',
    sageInk: '#0F766E',
    sageSoft: 'rgba(13, 148, 136, 0.12)',
    sageBorder: 'rgba(13, 148, 136, 0.34)',
    ochre: '#D97706',
    ochreInk: '#B45309',
    ochreSoft: 'rgba(217, 119, 6, 0.12)',
    q1Bg: 'rgba(253, 245, 247, 0.92)',
    q1Border: '#F2CED7',
    q2Bg: 'rgba(244, 245, 255, 0.92)',
    q2Border: '#D2D6FA',
    q3Bg: 'rgba(254, 250, 240, 0.92)',
    q3Border: '#F0DFB4',
    q4Bg: 'rgba(245, 246, 250, 0.92)',
    q4Border: '#DFE3EC',
    todayBg: 'rgba(79, 70, 229, 0.08)',
  }),

  // 5. Linear Light
  makePreset({
    id: 'linear-light',
    name: 'Linear 浅色',
    nameEn: 'Linear Light',
    group: 'light',
    bgRgb: '247, 248, 250',
    bgHex: '#F7F8FA',
    surface: '#FFFFFF',
    surfaceSoft: 'rgba(255, 255, 255, 0.92)',
    surfaceSubtle: '#F9FAFB',
    surfaceMuted: 'rgba(238, 240, 245, 0.72)',
    recessed: '#EDEFF3',
    border: '#E4E6EC',
    borderStrong: '#D5D8E2',
    borderGrid: '#F0F1F5',
    ink: '#22242B',
    inkStrong: '#111217',
    inkSecondary: '#5B6070',
    inkMuted: '#7E8494',
    inkFaint: '#A3A8B6',
    accent: '#5E6AD2',
    accentHover: '#4C58C4',
    accentInk: '#4C58C4',
    accentSoft: 'rgba(94, 106, 210, 0.12)',
    accentBorder: 'rgba(94, 106, 210, 0.42)',
    sage: '#26B5CE',
    sageInk: '#168399',
    sageSoft: 'rgba(38, 181, 206, 0.13)',
    sageBorder: 'rgba(38, 181, 206, 0.35)',
    ochre: '#E2993B',
    ochreInk: '#A86A1B',
    ochreSoft: 'rgba(226, 153, 59, 0.14)',
    q1Bg: 'rgba(253, 246, 246, 0.92)',
    q1Border: '#F0CFD1',
    q2Bg: 'rgba(244, 246, 254, 0.92)',
    q2Border: '#D3D7F4',
    q3Bg: 'rgba(253, 249, 242, 0.92)',
    q3Border: '#EEDBB9',
    q4Bg: 'rgba(247, 248, 250, 0.92)',
    q4Border: '#E4E6EC',
    todayBg: 'rgba(94, 106, 210, 0.08)',
  }),

  // 6. Gemini Light
  makePreset({
    id: 'gemini-light',
    name: 'Gemini 浅色',
    nameEn: 'Gemini Light',
    group: 'light',
    bgRgb: '240, 244, 249',
    bgHex: '#F0F4F9',
    surface: '#FFFFFF',
    surfaceSoft: 'rgba(255, 255, 255, 0.92)',
    surfaceSubtle: '#F8FAFD',
    surfaceMuted: 'rgba(227, 234, 244, 0.72)',
    recessed: '#E3EAF4',
    border: '#D8E1EE',
    borderStrong: '#C5D2E5',
    borderGrid: '#E9EFF7',
    ink: '#1F1F1F',
    inkStrong: '#0B1220',
    inkSecondary: '#444746',
    inkMuted: '#6F757D',
    inkFaint: '#9AA0A6',
    accent: '#1A73E8',
    accentHover: '#1557B0',
    accentInk: '#1A73E8',
    accentSoft: 'rgba(26, 115, 232, 0.11)',
    accentBorder: 'rgba(26, 115, 232, 0.4)',
    sage: '#1E8E3E',
    sageInk: '#137333',
    sageSoft: 'rgba(30, 142, 62, 0.12)',
    sageBorder: 'rgba(30, 142, 62, 0.34)',
    ochre: '#E37400',
    ochreInk: '#B06000',
    ochreSoft: 'rgba(227, 116, 0, 0.13)',
    q1Bg: 'rgba(254, 246, 245, 0.92)',
    q1Border: '#F4CFCB',
    q2Bg: 'rgba(241, 247, 254, 0.92)',
    q2Border: '#C6DDF9',
    q3Bg: 'rgba(254, 249, 240, 0.92)',
    q3Border: '#F3DCAC',
    q4Bg: 'rgba(248, 250, 253, 0.92)',
    q4Border: '#D8E1EE',
    todayBg: 'rgba(26, 115, 232, 0.09)',
  }),

  // ==================== Dark Themes (9) ====================

  // 7. Claude Dark
  makePreset({
    id: 'claude-dark',
    name: 'Claude 暖黑',
    nameEn: 'Claude Dark',
    group: 'dark',
    bgRgb: '30, 29, 26',
    bgHex: '#1E1D1A',
    surface: '#292723',
    surfaceSoft: 'rgba(41, 39, 35, 0.9)',
    surfaceSubtle: '#23211E',
    surfaceMuted: 'rgba(24, 23, 20, 0.72)',
    recessed: '#181714',
    border: '#38352F',
    borderStrong: '#46423B',
    borderGrid: '#2F2C27',
    ink: '#ECE9E2',
    inkStrong: '#F7F4ED',
    inkSecondary: '#BDB7AB',
    inkMuted: '#8F897E',
    inkFaint: '#666159',
    accent: '#E08666',
    accentHover: '#EA9678',
    accentInk: '#F2A68A',
    accentSoft: 'rgba(224, 134, 102, 0.18)',
    accentBorder: 'rgba(224, 134, 102, 0.45)',
    sage: '#6FA388',
    sageInk: '#9FD0B6',
    sageSoft: 'rgba(111, 163, 136, 0.18)',
    sageBorder: 'rgba(111, 163, 136, 0.38)',
    ochre: '#D69F52',
    ochreInk: '#ECC080',
    ochreSoft: 'rgba(214, 159, 82, 0.18)',
    q1Bg: 'rgba(46, 36, 32, 0.85)',
    q1Border: 'rgba(224, 134, 102, 0.3)',
    q2Bg: 'rgba(34, 43, 38, 0.85)',
    q2Border: 'rgba(111, 163, 136, 0.28)',
    q3Bg: 'rgba(44, 39, 30, 0.85)',
    q3Border: 'rgba(214, 159, 82, 0.28)',
    q4Bg: 'rgba(37, 35, 32, 0.85)',
    q4Border: '#3A3731',
    todayBg: 'rgba(54, 41, 35, 0.65)',
  }),

  // 8. Codex Dark (OpenAI)
  makePreset({
    id: 'codex-dark',
    name: 'Codex 深邃黑',
    nameEn: 'Codex Dark',
    group: 'dark',
    bgRgb: '17, 17, 19',
    bgHex: '#111113',
    surface: '#1B1B1F',
    surfaceSoft: 'rgba(27, 27, 31, 0.92)',
    surfaceSubtle: '#151518',
    surfaceMuted: 'rgba(12, 12, 14, 0.76)',
    recessed: '#0D0D0F',
    border: '#2B2B31',
    borderStrong: '#3A3A42',
    borderGrid: '#222228',
    ink: '#E7E7EC',
    inkStrong: '#FAFAFC',
    inkSecondary: '#A8A8B3',
    inkMuted: '#7C7C88',
    inkFaint: '#555560',
    accent: '#19C37D',
    accentHover: '#2BD48E',
    accentInk: '#34D399',
    accentSoft: 'rgba(25, 195, 125, 0.16)',
    accentBorder: 'rgba(25, 195, 125, 0.42)',
    sage: '#60A5FA',
    sageInk: '#93C5FD',
    sageSoft: 'rgba(96, 165, 250, 0.15)',
    sageBorder: 'rgba(96, 165, 250, 0.35)',
    ochre: '#F59E0B',
    ochreInk: '#FBBF24',
    ochreSoft: 'rgba(245, 158, 11, 0.16)',
    q1Bg: 'rgba(40, 24, 27, 0.86)',
    q1Border: 'rgba(248, 113, 113, 0.32)',
    q2Bg: 'rgba(19, 36, 31, 0.86)',
    q2Border: 'rgba(25, 195, 125, 0.32)',
    q3Bg: 'rgba(40, 33, 20, 0.86)',
    q3Border: 'rgba(245, 158, 11, 0.3)',
    q4Bg: 'rgba(27, 27, 31, 0.88)',
    q4Border: '#2B2B31',
    todayBg: 'rgba(25, 195, 125, 0.11)',
  }),

  // 9. GitHub Dark
  makePreset({
    id: 'github-dark',
    name: 'GitHub 深色',
    nameEn: 'GitHub Dark',
    group: 'dark',
    bgRgb: '13, 17, 23',
    bgHex: '#0D1117',
    surface: '#161B22',
    surfaceSoft: 'rgba(22, 27, 34, 0.92)',
    surfaceSubtle: '#13171E',
    surfaceMuted: 'rgba(13, 17, 23, 0.72)',
    recessed: '#0A0D12',
    border: '#30363D',
    borderStrong: '#3D444D',
    borderGrid: '#21262D',
    ink: '#E6EDF3',
    inkStrong: '#F0F6FC',
    inkSecondary: '#9198A1',
    inkMuted: '#7D8590',
    inkFaint: '#545D68',
    accent: '#58A6FF',
    accentHover: '#79C0FF',
    accentInk: '#79C0FF',
    accentSoft: 'rgba(88, 166, 255, 0.16)',
    accentBorder: 'rgba(88, 166, 255, 0.42)',
    sage: '#3FB950',
    sageInk: '#7EE787',
    sageSoft: 'rgba(63, 185, 80, 0.16)',
    sageBorder: 'rgba(63, 185, 80, 0.36)',
    ochre: '#D29922',
    ochreInk: '#E3B341',
    ochreSoft: 'rgba(210, 153, 34, 0.16)',
    q1Bg: 'rgba(38, 22, 26, 0.85)',
    q1Border: 'rgba(248, 81, 73, 0.32)',
    q2Bg: 'rgba(20, 31, 46, 0.85)',
    q2Border: 'rgba(88, 166, 255, 0.3)',
    q3Bg: 'rgba(38, 31, 18, 0.85)',
    q3Border: 'rgba(210, 153, 34, 0.3)',
    q4Bg: 'rgba(22, 27, 34, 0.88)',
    q4Border: '#30363D',
    todayBg: 'rgba(31, 111, 235, 0.14)',
  }),

  // 10. Cursor Dark
  makePreset({
    id: 'cursor-dark',
    name: 'Cursor 深色',
    nameEn: 'Cursor Dark',
    group: 'dark',
    bgRgb: '18, 19, 24',
    bgHex: '#121318',
    surface: '#1A1C23',
    surfaceSoft: 'rgba(26, 28, 35, 0.92)',
    surfaceSubtle: '#15171D',
    surfaceMuted: 'rgba(13, 14, 18, 0.76)',
    recessed: '#0E1014',
    border: '#2A2D38',
    borderStrong: '#383C4B',
    borderGrid: '#222530',
    ink: '#E4E7F2',
    inkStrong: '#F6F7FB',
    inkSecondary: '#A1A8BD',
    inkMuted: '#757D94',
    inkFaint: '#52586B',
    accent: '#818CF8',
    accentHover: '#9AA4FB',
    accentInk: '#A5B4FC',
    accentSoft: 'rgba(129, 140, 248, 0.18)',
    accentBorder: 'rgba(129, 140, 248, 0.44)',
    sage: '#2DD4BF',
    sageInk: '#5EEAD4',
    sageSoft: 'rgba(45, 212, 191, 0.15)',
    sageBorder: 'rgba(45, 212, 191, 0.35)',
    ochre: '#FBBF24',
    ochreInk: '#FCD34D',
    ochreSoft: 'rgba(251, 191, 36, 0.16)',
    q1Bg: 'rgba(42, 26, 35, 0.86)',
    q1Border: 'rgba(251, 113, 133, 0.34)',
    q2Bg: 'rgba(27, 30, 52, 0.86)',
    q2Border: 'rgba(129, 140, 248, 0.34)',
    q3Bg: 'rgba(42, 36, 24, 0.86)',
    q3Border: 'rgba(251, 191, 36, 0.3)',
    q4Bg: 'rgba(26, 28, 35, 0.88)',
    q4Border: '#2A2D38',
    todayBg: 'rgba(129, 140, 248, 0.12)',
  }),

  // 11. Linear Dark
  makePreset({
    id: 'linear-dark',
    name: 'Linear 深色',
    nameEn: 'Linear Dark',
    group: 'dark',
    bgRgb: '15, 16, 20',
    bgHex: '#0F1014',
    surface: '#17181E',
    surfaceSoft: 'rgba(23, 24, 30, 0.92)',
    surfaceSubtle: '#131419',
    surfaceMuted: 'rgba(11, 12, 16, 0.78)',
    recessed: '#0C0D11',
    border: '#272935',
    borderStrong: '#343748',
    borderGrid: '#1F202A',
    ink: '#E6E8F0',
    inkStrong: '#F7F8FA',
    inkSecondary: '#9CA1B4',
    inkMuted: '#72778B',
    inkFaint: '#505568',
    accent: '#7E8CE0',
    accentHover: '#95A2EB',
    accentInk: '#A3AEF0',
    accentSoft: 'rgba(126, 140, 224, 0.18)',
    accentBorder: 'rgba(126, 140, 224, 0.44)',
    sage: '#4CC9B0',
    sageInk: '#77DEC9',
    sageSoft: 'rgba(76, 201, 176, 0.15)',
    sageBorder: 'rgba(76, 201, 176, 0.35)',
    ochre: '#E7B15D',
    ochreInk: '#F0C682',
    ochreSoft: 'rgba(231, 177, 93, 0.16)',
    q1Bg: 'rgba(40, 25, 30, 0.86)',
    q1Border: 'rgba(229, 107, 111, 0.32)',
    q2Bg: 'rgba(25, 29, 48, 0.86)',
    q2Border: 'rgba(126, 140, 224, 0.32)',
    q3Bg: 'rgba(40, 34, 24, 0.86)',
    q3Border: 'rgba(231, 177, 93, 0.3)',
    q4Bg: 'rgba(23, 24, 30, 0.88)',
    q4Border: '#272935',
    todayBg: 'rgba(126, 140, 224, 0.12)',
  }),

  // 12. Vercel Dark (Geist)
  makePreset({
    id: 'vercel-dark',
    name: 'Vercel 暗夜',
    nameEn: 'Vercel Dark',
    group: 'dark',
    bgRgb: '10, 10, 10',
    bgHex: '#0A0A0A',
    surface: '#141414',
    surfaceSoft: 'rgba(20, 20, 20, 0.94)',
    surfaceSubtle: '#101010',
    surfaceMuted: 'rgba(8, 8, 8, 0.8)',
    recessed: '#070707',
    border: '#262626',
    borderStrong: '#383838',
    borderGrid: '#1C1C1C',
    ink: '#EDEDED',
    inkStrong: '#FFFFFF',
    inkSecondary: '#A1A1A1',
    inkMuted: '#737373',
    inkFaint: '#525252',
    accent: '#3291FF',
    accentHover: '#5AA7FF',
    accentInk: '#5AA7FF',
    accentSoft: 'rgba(50, 145, 255, 0.16)',
    accentBorder: 'rgba(50, 145, 255, 0.44)',
    sage: '#50E3C2',
    sageInk: '#79EBD2',
    sageSoft: 'rgba(80, 227, 194, 0.14)',
    sageBorder: 'rgba(80, 227, 194, 0.34)',
    ochre: '#F5A623',
    ochreInk: '#F7B955',
    ochreSoft: 'rgba(245, 166, 35, 0.16)',
    q1Bg: 'rgba(38, 18, 20, 0.88)',
    q1Border: 'rgba(255, 77, 79, 0.34)',
    q2Bg: 'rgba(16, 28, 42, 0.88)',
    q2Border: 'rgba(50, 145, 255, 0.32)',
    q3Bg: 'rgba(38, 30, 16, 0.88)',
    q3Border: 'rgba(245, 166, 35, 0.3)',
    q4Bg: 'rgba(20, 20, 20, 0.9)',
    q4Border: '#262626',
    todayBg: 'rgba(50, 145, 255, 0.12)',
  }),

  // 13. Windsurf Dark
  makePreset({
    id: 'windsurf-dark',
    name: 'Windsurf 深青',
    nameEn: 'Windsurf Teal',
    group: 'dark',
    bgRgb: '12, 22, 25',
    bgHex: '#0C1619',
    surface: '#122126',
    surfaceSoft: 'rgba(18, 33, 38, 0.92)',
    surfaceSubtle: '#0F1B1F',
    surfaceMuted: 'rgba(9, 17, 20, 0.78)',
    recessed: '#091114',
    border: '#1F353C',
    borderStrong: '#2C4952',
    borderGrid: '#182A30',
    ink: '#E2F0F2',
    inkStrong: '#F2FAFB',
    inkSecondary: '#98B6BD',
    inkMuted: '#6A8A92',
    inkFaint: '#4A666E',
    accent: '#2EE6B8',
    accentHover: '#52ECC5',
    accentInk: '#52ECC5',
    accentSoft: 'rgba(46, 230, 184, 0.16)',
    accentBorder: 'rgba(46, 230, 184, 0.42)',
    sage: '#38BDF8',
    sageInk: '#7DD3FC',
    sageSoft: 'rgba(56, 189, 248, 0.15)',
    sageBorder: 'rgba(56, 189, 248, 0.35)',
    ochre: '#FBBF24',
    ochreInk: '#FCD34D',
    ochreSoft: 'rgba(251, 191, 36, 0.16)',
    q1Bg: 'rgba(40, 26, 30, 0.86)',
    q1Border: 'rgba(248, 113, 113, 0.32)',
    q2Bg: 'rgba(16, 40, 42, 0.86)',
    q2Border: 'rgba(46, 230, 184, 0.32)',
    q3Bg: 'rgba(38, 36, 22, 0.86)',
    q3Border: 'rgba(251, 191, 36, 0.3)',
    q4Bg: 'rgba(18, 33, 38, 0.88)',
    q4Border: '#1F353C',
    todayBg: 'rgba(46, 230, 184, 0.11)',
  }),

  // 14. Gemini Dark
  makePreset({
    id: 'gemini-dark',
    name: 'Gemini 深色',
    nameEn: 'Gemini Dark',
    group: 'dark',
    bgRgb: '19, 19, 20',
    bgHex: '#131314',
    surface: '#1E1F20',
    surfaceSoft: 'rgba(30, 31, 32, 0.92)',
    surfaceSubtle: '#18191B',
    surfaceMuted: 'rgba(15, 15, 16, 0.78)',
    recessed: '#101112',
    border: '#303134',
    borderStrong: '#3F4146',
    borderGrid: '#262729',
    ink: '#E3E3E3',
    inkStrong: '#F5F6F8',
    inkSecondary: '#A8ABB0',
    inkMuted: '#7F848C',
    inkFaint: '#5B6068',
    accent: '#8AB4F8',
    accentHover: '#A8C7FA',
    accentInk: '#A8C7FA',
    accentSoft: 'rgba(138, 180, 248, 0.16)',
    accentBorder: 'rgba(138, 180, 248, 0.42)',
    sage: '#81C995',
    sageInk: '#A8DAB5',
    sageSoft: 'rgba(129, 201, 149, 0.15)',
    sageBorder: 'rgba(129, 201, 149, 0.34)',
    ochre: '#FDD663',
    ochreInk: '#FDE293',
    ochreSoft: 'rgba(253, 214, 99, 0.16)',
    q1Bg: 'rgba(42, 26, 26, 0.86)',
    q1Border: 'rgba(242, 139, 130, 0.34)',
    q2Bg: 'rgba(24, 34, 48, 0.86)',
    q2Border: 'rgba(138, 180, 248, 0.32)',
    q3Bg: 'rgba(42, 36, 22, 0.86)',
    q3Border: 'rgba(253, 214, 99, 0.3)',
    q4Bg: 'rgba(30, 31, 32, 0.88)',
    q4Border: '#303134',
    todayBg: 'rgba(138, 180, 248, 0.12)',
  }),

  // 15. Raycast Dark
  makePreset({
    id: 'raycast-dark',
    name: 'Raycast 暗红',
    nameEn: 'Raycast Dark',
    group: 'dark',
    bgRgb: '20, 20, 23',
    bgHex: '#141417',
    surface: '#1D1D22',
    surfaceSoft: 'rgba(29, 29, 34, 0.92)',
    surfaceSubtle: '#18181C',
    surfaceMuted: 'rgba(15, 15, 18, 0.78)',
    recessed: '#101013',
    border: '#2E2E36',
    borderStrong: '#3D3D47',
    borderGrid: '#25252C',
    ink: '#ECECF1',
    inkStrong: '#FFFFFF',
    inkSecondary: '#A8A8B6',
    inkMuted: '#7C7C8A',
    inkFaint: '#575763',
    accent: '#FF6363',
    accentHover: '#FF7E7E',
    accentInk: '#FF8585',
    accentSoft: 'rgba(255, 99, 99, 0.17)',
    accentBorder: 'rgba(255, 99, 99, 0.44)',
    sage: '#4ADE80',
    sageInk: '#86EFAC',
    sageSoft: 'rgba(74, 222, 128, 0.14)',
    sageBorder: 'rgba(74, 222, 128, 0.34)',
    ochre: '#FB923C',
    ochreInk: '#FDBA74',
    ochreSoft: 'rgba(251, 146, 60, 0.16)',
    q1Bg: 'rgba(46, 24, 27, 0.86)',
    q1Border: 'rgba(255, 99, 99, 0.36)',
    q2Bg: 'rgba(24, 38, 34, 0.86)',
    q2Border: 'rgba(74, 222, 128, 0.3)',
    q3Bg: 'rgba(46, 33, 22, 0.86)',
    q3Border: 'rgba(251, 146, 60, 0.32)',
    q4Bg: 'rgba(29, 29, 34, 0.88)',
    q4Border: '#2E2E36',
    todayBg: 'rgba(255, 99, 99, 0.12)',
  }),
];

export const LIGHT_THEME_PRESETS: ThemePreset[] = THEME_PRESETS.filter((t) => t.group === 'light');
export const DARK_THEME_PRESETS: ThemePreset[] = THEME_PRESETS.filter((t) => t.group === 'dark');

export function getThemePresetName(preset: ThemePreset, locale: 'zh-CN' | 'en-US'): string {
  return locale === 'en-US' ? preset.nameEn : preset.name;
}

export function resolveAppearance(mode: 'light' | 'dark' | 'system'): 'light' | 'dark' {
  if (mode === 'system') {
    const prefersDark =
      typeof window !== 'undefined' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches;
    return prefersDark ? 'dark' : 'light';
  }
  return mode;
}

export function resolveThemePreset(
  mode: 'light' | 'dark' | 'system',
  lightThemeId: string,
  darkThemeId: string,
): ThemePreset {
  const appearance = resolveAppearance(mode);
  if (appearance === 'dark') {
    return DARK_THEME_PRESETS.find((t) => t.id === darkThemeId) ?? DARK_THEME_PRESETS[0];
  }
  return LIGHT_THEME_PRESETS.find((t) => t.id === lightThemeId) ?? LIGHT_THEME_PRESETS[0];
}

export function applyThemePreset(
  mode: 'light' | 'dark' | 'system',
  lightThemeId: string,
  darkThemeId: string,
): ThemePreset {
  const preset = resolveThemePreset(mode, lightThemeId, darkThemeId);
  const root = document.documentElement;
  root.dataset.theme = preset.group;
  root.style.colorScheme = preset.group;
  for (const [key, value] of Object.entries(preset.vars)) {
    root.style.setProperty(key, value);
  }
  return preset;
}
