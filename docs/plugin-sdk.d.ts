/**
 * DesktopCalendar Source Plugin SDK (apiVersion: 1)
 *
 * Place a reference or copy of this file alongside your plugin's `index.js`
 * for IDE autocompletion and AI-assisted plugin authoring.
 */

export interface PluginContext {
  /** Validated instance configuration defined by `manifest.json -> configSchema`. */
  readonly config: Record<string, string | number | boolean>;

  /** Target sync time range computed by DesktopCalendar (Unix seconds). */
  readonly window: {
    readonly now: number;
    readonly pastDays: number;
    readonly futureDays: number;
    readonly startAt: number;
    readonly endAt: number;
  };

  /** Current UI locale. */
  readonly locale: 'zh-CN' | 'en-US';

  /** Sandboxed HTTP client governed by `permissions.network`, OS CA roots, and system proxy. */
  readonly http: {
    fetch(url: string, options?: HttpRequestOptions): Promise<HttpResponse>;
  };

  /** Per-source-instance KV store (max 64 KB). Committed atomically only when `sync()` succeeds. */
  readonly state: {
    get<T = unknown>(key: string): T | null;
    set(key: string, value: unknown): void;
    delete(key: string): void;
  };

  /** Structured logger. Secret config values are automatically redacted by the host. */
  readonly log: {
    debug(message: string, data?: unknown): void;
    info(message: string, data?: unknown): void;
    warn(message: string, data?: unknown): void;
    error(message: string, data?: unknown): void;
  };
}

export interface HttpRequestOptions {
  method?: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD';
  headers?: Record<string, string>;
  query?: Record<string, string | number | boolean>;
  body?: string;
  json?: unknown;
  form?: Record<string, string>;
  /** Per-request timeout in ms (capped at 15000ms). */
  timeoutMs?: number;
}

export interface HttpResponse {
  status: number;
  ok: boolean;
  headers: Record<string, string>;
  text(): string;
  json<T = unknown>(): T;
}

export type ExternalSchedule =
  | { kind: 'none' }
  | { kind: 'all_day'; start_date: string; end_date: string }
  | {
      kind: 'timed';
      /** RFC 3339 string (e.g. "2026-12-15T14:00:00+08:00") or Unix seconds */
      start_at: string | number;
      /** Required for `kind: 'meeting'`, optional for `kind: 'task'` */
      end_at?: string | number | null;
    };

export interface ExternalTodoWire {
  /** Stable unique ID within this source instance for idempotent deduplication */
  external_id: string;
  title: string;
  notes?: string;
  /** Optional http:// or https:// meeting/detail link */
  link?: string;
  /** Default: 'task'. Use 'meeting' for calendar meetings (requires timed schedule with end_at). */
  kind?: 'task' | 'meeting';
  schedule: ExternalSchedule;
  /** Optional initial flags (only applied on first import; never overwrite local edits). */
  important?: boolean | null;
  urgent?: boolean | null;
}

export interface SyncResult {
  /** 'full' (default): removes uncompleted items absent from snapshot; 'upsert': add/update only. */
  mode?: 'full' | 'upsert';
  /** Set true (e.g. on HTTP 304) to skip database write. */
  notModified?: boolean;
  items: ExternalTodoWire[];
}

export interface TestConnectionResult {
  ok: boolean;
  message?: string;
}

export function sync(ctx: PluginContext): Promise<SyncResult> | SyncResult;

export function testConnection(
  ctx: PluginContext,
): Promise<TestConnectionResult> | TestConnectionResult;
