/**
 * 示例插件：公司内网会议同步模板
 *
 * 期望内网接口 GET <baseUrl>/api/meetings?from=<unix>&to=<unix> 返回：
 * {
 *   "meetings": [
 *     {
 *       "id": "mtg-1001",
 *       "subject": "架构评审会",
 *       "room": "3F 会议室 B",
 *       "joinUrl": "https://meeting.corp.internal/join/1001",
 *       "startTime": "2026-12-15T14:00:00+08:00",
 *       "endTime": "2026-12-15T15:00:00+08:00",
 *       "optional": false
 *     }
 *   ]
 * }
 */

function buildAuthHeaders(config) {
  const cred = String(config.credential || '').trim();
  if (!cred) return {};
  if (config.authMode === 'cookie') {
    return { Cookie: cred };
  }
  return {
    Authorization: cred.startsWith('Bearer ') ? cred : `Bearer ${cred}`,
  };
}

function normalizeBaseUrl(config) {
  return String(config.baseUrl || '').trim().replace(/\/+$/, '');
}

export async function testConnection(ctx) {
  const base = normalizeBaseUrl(ctx.config);
  const res = await ctx.http.fetch(`${base}/api/meetings`, {
    headers: buildAuthHeaders(ctx.config),
    query: { from: ctx.window.startAt, to: ctx.window.endAt },
  });
  if (!res.ok) {
    return { ok: false, message: `HTTP ${res.status}` };
  }
  const data = res.json();
  const count = Array.isArray(data.meetings) ? data.meetings.length : 0;
  return { ok: true, message: `连接成功，检测到 ${count} 条会议` };
}

export async function sync(ctx) {
  const base = normalizeBaseUrl(ctx.config);
  const headers = buildAuthHeaders(ctx.config);
  const etag = ctx.state.get('etag');
  if (etag) {
    headers['If-None-Match'] = String(etag);
  }

  ctx.log.info('Requesting intranet meetings', {
    from: ctx.window.startAt,
    to: ctx.window.endAt,
  });

  const res = await ctx.http.fetch(`${base}/api/meetings`, {
    headers,
    query: {
      from: ctx.window.startAt,
      to: ctx.window.endAt,
    },
  });

  if (res.status === 304) {
    ctx.log.info('Meetings unchanged (304 Not Modified)');
    return { notModified: true, items: [] };
  }
  if (!res.ok) {
    throw new Error(`拉取会议失败 (HTTP ${res.status})`);
  }

  if (res.headers['etag']) {
    ctx.state.set('etag', res.headers['etag']);
  }

  const data = res.json();
  const meetings = Array.isArray(data.meetings) ? data.meetings : [];

  const items = meetings
    .filter((m) => ctx.config.includeOptional || !m.optional)
    .filter((m) => m && m.id && m.subject && m.startTime && m.endTime)
    .map((m) => ({
      external_id: String(m.id),
      title: String(m.subject).trim(),
      notes: m.room ? `会议室：${m.room}` : '',
      link: typeof m.joinUrl === 'string' ? m.joinUrl : '',
      kind: 'meeting',
      schedule: {
        kind: 'timed',
        start_at: m.startTime,
        end_at: m.endTime,
      },
    }));

  ctx.log.info(`Mapped ${items.length} meetings`);
  return { mode: 'full', items };
}
