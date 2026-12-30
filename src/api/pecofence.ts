import { ref } from 'vue';

export interface PecoFenceHttpResponse {
  status: number;
  headers: Record<string, string>;
  body: string;
}

export interface PecoFenceApi {
  settings: Record<string, unknown>;
  lang: string;
  theme: 'light' | 'dark';
  fence?: { id: string; width: number; height: number };
  on: (event: string, fn: (data?: unknown) => void) => void;
  open?: (url: string) => Promise<void>;
  clipboard?: {
    write?: (text: string) => Promise<void>;
  };
  http: {
    get: (
      url: string,
      opts?: { headers?: Record<string, string> },
    ) => Promise<PecoFenceHttpResponse>;
    post: (
      url: string,
      opts?: { headers?: Record<string, string>; body?: string },
    ) => Promise<PecoFenceHttpResponse>;
  };
}

declare global {
  interface Window {
    pf?: PecoFenceApi;
  }
}

export const PECOFENCE_BRIDGE_PORT = 17890;
const BASE_URL = `http://127.0.0.1:${PECOFENCE_BRIDGE_PORT}/api/v1`;

export type PecoFenceConnectionState = 'ready' | 'missing_token' | 'offline';
export const pecofenceConnectionState = ref<PecoFenceConnectionState>('ready');
export const pecofenceLastError = ref<string>('');

export function isPecoFenceRuntime(): boolean {
  return (
    typeof window !== 'undefined' &&
    typeof window.pf !== 'undefined' &&
    typeof window.pf?.http?.post === 'function'
  );
}

export function getPecoFenceApi(): PecoFenceApi | null {
  return isPecoFenceRuntime() ? window.pf! : null;
}

export function getPecoFenceToken(): string {
  const pf = getPecoFenceApi();
  const raw = pf?.settings?.token;
  return typeof raw === 'string' ? raw.trim() : '';
}

function authHeaders(token: string): Record<string, string> {
  return {
    'Content-Type': 'application/json',
    Authorization: `Bearer ${token}`,
  };
}

export async function pecofenceInvoke<T>(
  command: string,
  args: Record<string, unknown> = {},
): Promise<T> {
  const pf = getPecoFenceApi();
  if (!pf) {
    throw new Error('PecoFence runtime unavailable');
  }
  const token = getPecoFenceToken();
  if (!token) {
    pecofenceConnectionState.value = 'missing_token';
    pecofenceLastError.value = 'Access key is not configured in PecoFence plugin settings.';
    throw new Error(pecofenceLastError.value);
  }

  let resp: PecoFenceHttpResponse;
  try {
    resp = await pf.http.post(`${BASE_URL}/bridge`, {
      headers: authHeaders(token),
      body: JSON.stringify({ command, args }),
    });
  } catch (err) {
    pecofenceConnectionState.value = 'offline';
    pecofenceLastError.value = err instanceof Error ? err.message : String(err);
    throw err;
  }

  if (resp.status === 401) {
    pecofenceConnectionState.value = 'offline';
    pecofenceLastError.value = 'Invalid access key (HTTP 401).';
    throw new Error(pecofenceLastError.value);
  }

  if (resp.status < 200 || resp.status >= 300) {
    let msg = `Bridge error (HTTP ${resp.status})`;
    try {
      const parsed = JSON.parse(resp.body) as { error?: { message?: string } };
      if (parsed?.error?.message) msg = parsed.error.message;
    } catch {
      if (resp.body) msg = resp.body;
    }
    throw new Error(msg);
  }

  pecofenceConnectionState.value = 'ready';
  pecofenceLastError.value = '';
  if (!resp.body) {
    return undefined as T;
  }
  return JSON.parse(resp.body) as T;
}

export async function pecofenceOpenExternalUrl(url: string): Promise<void> {
  const trimmed = url.trim();
  if (!trimmed) return;
  try {
    await pecofenceInvoke('open_external_url', { url: trimmed });
    return;
  } catch {
    // Fallback to PecoFence native pf.open if bridge is unreachable
  }
  const pf = getPecoFenceApi();
  if (pf?.open) {
    try {
      await pf.open(trimmed);
      return;
    } catch {
      // Host not declared in manifest links
    }
  }
  window.open(trimmed, '_blank', 'noopener,noreferrer');
}

export async function pecofenceWriteClipboard(text: string): Promise<void> {
  const pf = getPecoFenceApi();
  if (pf?.clipboard?.write) {
    await pf.clipboard.write(text);
    return;
  }
  await navigator.clipboard.writeText(text);
}

export function subscribePecoFenceChanges(onChange: () => void): () => void {
  const pf = getPecoFenceApi();
  if (!pf) return () => {};

  let lastVersion: number | null = null;
  let visible = true;
  let stopped = false;
  let timer: number | null = null;

  async function pollVersion() {
    if (stopped || !visible) return;
    const token = getPecoFenceToken();
    if (!token) {
      pecofenceConnectionState.value = 'missing_token';
      return;
    }
    try {
      const resp = await pf!.http.get(`${BASE_URL}/version`, {
        headers: { Authorization: `Bearer ${token}` },
      });
      if (resp.status === 401) {
        pecofenceConnectionState.value = 'offline';
        return;
      }
      if (resp.status === 200) {
        const wasOffline = pecofenceConnectionState.value !== 'ready';
        pecofenceConnectionState.value = 'ready';
        pecofenceLastError.value = '';
        const data = JSON.parse(resp.body) as { version?: number };
        const ver = typeof data.version === 'number' ? data.version : null;
        if (wasOffline || (ver !== null && lastVersion !== null && ver !== lastVersion)) {
          lastVersion = ver;
          onChange();
        } else if (ver !== null) {
          lastVersion = ver;
        }
      }
    } catch {
      pecofenceConnectionState.value = 'offline';
    }
  }

  function startTimer() {
    if (timer !== null) window.clearInterval(timer);
    timer = window.setInterval(() => {
      void pollVersion();
    }, 3000);
  }

  function stopTimer() {
    if (timer !== null) {
      window.clearInterval(timer);
      timer = null;
    }
  }

  pf.on('hide', () => {
    visible = false;
    stopTimer();
  });

  pf.on('show', () => {
    visible = true;
    void pollVersion();
    startTimer();
  });

  pf.on('settings', () => {
    lastVersion = null;
    void pollVersion().then(() => {
      if (pecofenceConnectionState.value === 'ready') {
        onChange();
      }
    });
  });

  void pollVersion();
  startTimer();

  return () => {
    stopped = true;
    stopTimer();
  };
}
