# 外部推送脚本示例

`push-todo.sh` 演示如何通过本机 HTTP 推送接口（`127.0.0.1:17890`）向 DesktopCalendar 快速写入待办，可直接用于终端、Raycast Script Command、Apple 快捷指令或 cron 定时任务。

## 准备

1. 在 DesktopCalendar 顶栏点击 **「来源」** → **新增来源** → 类型选择 **本机 HTTP 推送目标**，记下生成的 `source_id`。
2. 在同一弹窗下方开启 **本机 HTTP 推送服务（127.0.0.1）**，复制 `Token`。

## 用法

```bash
chmod +x scripts/push-todo.sh

export DC_TOKEN="<你的 Token>"
export DC_SOURCE="<你的 source_id>"

# 1. 推送一条无排期待办到 Q1
./scripts/push-todo.sh --title "处理线上告警" --important --urgent

# 2. 推送一条指定日期的全天待办
./scripts/push-todo.sh --title "提交周报" --date 2026-12-18 --important

# 3. 推送一条定时会议（结束后自动勾选完成）
./scripts/push-todo.sh \
  --id "standup-20261215" \
  --title "项目早会" \
  --meeting \
  --start "2026-12-15T10:00:00+08:00" \
  --end "2026-12-15T10:30:00+08:00"
```
