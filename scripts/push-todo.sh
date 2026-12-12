#!/usr/bin/env bash
set -euo pipefail

# Quick CLI to push a todo/meeting into DesktopCalendar's Local HTTP Push server.
#
# Required env vars:
#   DC_TOKEN   Bearer token copied from DesktopCalendar -> 来源 -> 本机 HTTP 推送服务
#   DC_SOURCE  Source ID of a `local_push` source (e.g. src_019...)
# Optional:
#   DC_URL     Base URL (default: http://127.0.0.1:17890/api/v1)
#
# Examples:
#   ./scripts/push-todo.sh --title "检查夜间构建" --date 2026-12-15 --important --urgent
#   ./scripts/push-todo.sh --title "技术评审" --meeting --start 2026-12-15T14:00:00+08:00 --end 2026-12-15T15:00:00+08:00

DC_URL="${DC_URL:-http://127.0.0.1:17890/api/v1}"
TITLE=""
EXT_ID="cli-$(date +%s)"
KIND="task"
DATE_VAL=""
START_AT=""
END_AT=""
NOTES=""
IMPORTANT="false"
URGENT="false"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --title) TITLE="$2"; shift 2 ;;
    --id) EXT_ID="$2"; shift 2 ;;
    --meeting) KIND="meeting"; shift ;;
    --date) DATE_VAL="$2"; shift 2 ;;
    --start) START_AT="$2"; shift 2 ;;
    --end) END_AT="$2"; shift 2 ;;
    --notes) NOTES="$2"; shift 2 ;;
    --important) IMPORTANT="true"; shift ;;
    --urgent) URGENT="true"; shift ;;
    *) echo "Unknown arg: $1" >&2; exit 1 ;;
  esac
done

if [[ -z "${DC_TOKEN:-}" || -z "${DC_SOURCE:-}" || -z "$TITLE" ]]; then
  echo "Usage: DC_TOKEN=... DC_SOURCE=... $0 --title \"...\" [--date YYYY-MM-DD | --start RFC3339 --end RFC3339] [--meeting] [--important] [--urgent]" >&2
  exit 1
fi

PAYLOAD="$(python3 - "$EXT_ID" "$TITLE" "$NOTES" "$KIND" "$DATE_VAL" "$START_AT" "$END_AT" "$IMPORTANT" "$URGENT" <<'PY'
import json, sys
ext_id, title, notes, kind, date_val, start_at, end_at, imp, urg = sys.argv[1:10]
if start_at:
    schedule = {"kind": "timed", "start_at": start_at, "end_at": end_at or None}
elif date_val:
    schedule = {"kind": "all_day", "start_date": date_val, "end_date": date_val}
else:
    schedule = {"kind": "none"}
item = {
    "external_id": ext_id,
    "title": title,
    "notes": notes,
    "kind": kind,
    "schedule": schedule,
    "important": imp == "true",
    "urgent": urg == "true",
}
print(json.dumps({"items": [item]}, ensure_ascii=False))
PY
)"

curl -fsS -X POST "$DC_URL/sources/$DC_SOURCE/items" \
  -H "Authorization: Bearer $DC_TOKEN" \
  -H "Content-Type: application/json" \
  -d "$PAYLOAD"
echo
