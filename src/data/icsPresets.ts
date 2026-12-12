import type { Locale } from '@/types/domain';

export interface BuiltinIcsPreset {
  id: string;
  name: string;
  nameEn: string;
  tag: string;
  provider: 'opensource' | 'icloud';
  featured?: boolean;
  url: string;
  description: string;
  descriptionEn: string;
  pollIntervalMinutes: number;
  windowPastDays: number;
  windowFutureDays: number;
}

function icloudPreset(
  code: string,
  tag: string,
  nameZh: string,
  nameEn: string,
  featured = false,
): BuiltinIcsPreset {
  return {
    id: `icloud-${code}`,
    name: `${nameZh}节假日`,
    nameEn: `${nameEn} Holidays`,
    tag,
    provider: 'icloud',
    featured,
    url: `https://calendars.icloud.com/holidays/${code}.ics`,
    description: `${nameZh}公共假期日历`,
    descriptionEn: `${nameEn} public holidays calendar`,
    pollIntervalMinutes: 1440,
    windowPastDays: 30,
    windowFutureDays: 180,
  };
}

export function getIcsPresetName(preset: BuiltinIcsPreset, locale: Locale): string {
  return locale === 'en-US' ? preset.nameEn : preset.name;
}

export function getIcsPresetDesc(preset: BuiltinIcsPreset, locale: Locale): string {
  return locale === 'en-US' ? preset.descriptionEn : preset.description;
}

export const BUILTIN_ICS_PRESETS: BuiltinIcsPreset[] = [
  // Open-source China statutory holidays + weekend makeup workdays
  {
    id: 'cn-holidays-tiaoxiu',
    name: '中国节假日（含调休）',
    nameEn: 'China Holidays (incl. Makeup Days)',
    tag: 'CN',
    provider: 'opensource',
    featured: true,
    url: 'https://fastly.jsdelivr.net/gh/lanceliao/china-holiday-calender@master/holidayCal.ics',
    description: '中国法定节假日与周末调休补班安排',
    descriptionEn: 'China statutory holidays and weekend makeup workdays',
    pollIntervalMinutes: 1440,
    windowPastDays: 30,
    windowFutureDays: 180,
  },

  // Verified Apple iCloud Holiday Calendars (37 regions)
  icloudPreset('cn_zh', 'CN', '中国大陆', 'China Mainland'),
  icloudPreset('hk_zh', 'HK', '中国香港', 'Hong Kong', true),
  icloudPreset('tw_zh', 'TW', '中国台湾', 'Taiwan'),
  icloudPreset('us_en', 'US', '美国', 'United States', true),
  icloudPreset('ca_en', 'CA', '加拿大', 'Canada'),
  icloudPreset('gb_en', 'GB', '英国', 'United Kingdom'),
  icloudPreset('au_en', 'AU', '澳大利亚', 'Australia'),
  icloudPreset('nz_en', 'NZ', '新西兰', 'New Zealand'),
  icloudPreset('jp_ja', 'JP', '日本', 'Japan'),
  icloudPreset('kr_ko', 'KR', '韩国', 'South Korea'),
  icloudPreset('sg_en', 'SG', '新加坡', 'Singapore'),
  icloudPreset('my_en', 'MY', '马来西亚', 'Malaysia'),
  icloudPreset('th_th', 'TH', '泰国', 'Thailand'),
  icloudPreset('vn_vi', 'VN', '越南', 'Vietnam'),
  icloudPreset('in_en', 'IN', '印度', 'India'),
  icloudPreset('id_id', 'ID', '印度尼西亚', 'Indonesia'),
  icloudPreset('ph_en', 'PH', '菲律宾', 'Philippines'),
  icloudPreset('de_de', 'DE', '德国', 'Germany'),
  icloudPreset('fr_fr', 'FR', '法国', 'France'),
  icloudPreset('it_it', 'IT', '意大利', 'Italy'),
  icloudPreset('es_es', 'ES', '西班牙', 'Spain'),
  icloudPreset('nl_nl', 'NL', '荷兰', 'Netherlands'),
  icloudPreset('ch_de', 'CH', '瑞士', 'Switzerland'),
  icloudPreset('at_de', 'AT', '奥地利', 'Austria'),
  icloudPreset('be_fr', 'BE', '比利时', 'Belgium'),
  icloudPreset('pt_pt', 'PT', '葡萄牙', 'Portugal'),
  icloudPreset('pl_pl', 'PL', '波兰', 'Poland'),
  icloudPreset('se_sv', 'SE', '瑞典', 'Sweden'),
  icloudPreset('no_nb', 'NO', '挪威', 'Norway'),
  icloudPreset('dk_da', 'DK', '丹麦', 'Denmark'),
  icloudPreset('fi_fi', 'FI', '芬兰', 'Finland'),
  icloudPreset('ru_ru', 'RU', '俄罗斯', 'Russia'),
  icloudPreset('tr_tr', 'TR', '土耳其', 'Turkey'),
  icloudPreset('ae_ar', 'AE', '阿联酋', 'United Arab Emirates'),
  icloudPreset('il_he', 'IL', '以色列', 'Israel'),
  icloudPreset('br_pt', 'BR', '巴西', 'Brazil'),
  icloudPreset('mx_es', 'MX', '墨西哥', 'Mexico'),
];

export const FEATURED_ICS_PRESETS: BuiltinIcsPreset[] = BUILTIN_ICS_PRESETS.filter(
  (p) => p.featured,
);
