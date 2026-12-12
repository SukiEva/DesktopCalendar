<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { Bell, Calendar, Trash2, Video, X } from 'lucide-vue-next';
import {
  formatLocalDate,
  type RemindMinutes,
  type Schedule,
  type Todo,
  type TodoKind,
  type UpdateTodoInput,
} from '@/types/domain';

const props = defineProps<{
  todo: Todo | null;
}>();

const emit = defineEmits<{
  close: [];
  save: [input: UpdateTodoInput];
  delete: [id: string];
}>();

const title = ref('');
const notes = ref('');
const kind = ref<TodoKind>('task');
const important = ref(false);
const urgent = ref(false);
const scheduleKind = ref<'none' | 'all_day' | 'timed'>('none');
const startDate = ref('');
const endDate = ref('');
const startDateTime = ref('');
const endDateTime = ref('');
const remindBefore = ref<RemindMinutes | null>(null);
const errorMsg = ref('');

const REMIND_OPTIONS: Array<{ value: RemindMinutes | null; label: string }> = [
  { value: null, label: '不提醒' },
  { value: 0, label: '准时' },
  { value: 5, label: '提前 5 分钟' },
  { value: 10, label: '提前 10 分钟' },
  { value: 15, label: '提前 15 分钟' },
  { value: 30, label: '提前 30 分钟' },
  { value: 60, label: '提前 1 小时' },
];

function unixToLocalInput(unixSec: number): string {
  const d = new Date(unixSec * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function defaultTimedRange(): [string, string] {
  const start = new Date();
  start.setMinutes(0, 0, 0);
  start.setHours(start.getHours() + 1);
  const end = new Date(start.getTime() + 60 * 60 * 1000);
  return [
    unixToLocalInput(Math.floor(start.getTime() / 1000)),
    unixToLocalInput(Math.floor(end.getTime() / 1000)),
  ];
}

watch(
  () => props.todo,
  (t) => {
    errorMsg.value = '';
    if (!t) return;
    title.value = t.title;
    notes.value = t.notes;
    kind.value = t.kind;
    important.value = t.important;
    urgent.value = t.urgent;
    remindBefore.value = t.remind_before_minutes;

    const todayStr = formatLocalDate(new Date());
    const [defStart, defEnd] = defaultTimedRange();

    scheduleKind.value = t.schedule.kind;
    if (t.schedule.kind === 'all_day') {
      startDate.value = t.schedule.start_date;
      endDate.value = t.schedule.end_date;
      startDateTime.value = defStart;
      endDateTime.value = defEnd;
    } else if (t.schedule.kind === 'timed') {
      startDate.value = todayStr;
      endDate.value = todayStr;
      startDateTime.value = unixToLocalInput(t.schedule.start_at);
      endDateTime.value = t.schedule.end_at ? unixToLocalInput(t.schedule.end_at) : '';
    } else {
      startDate.value = todayStr;
      endDate.value = todayStr;
      startDateTime.value = defStart;
      endDateTime.value = defEnd;
    }
  },
  { immediate: true },
);

watch(kind, (nextKind) => {
  if (nextKind === 'meeting') {
    scheduleKind.value = 'timed';
    if (!startDateTime.value || !endDateTime.value) {
      const [s, e] = defaultTimedRange();
      if (!startDateTime.value) startDateTime.value = s;
      if (!endDateTime.value) endDateTime.value = e;
    }
  }
});

const isFromExternal = computed(() => Boolean(props.todo?.source_id));

function handleSave() {
  if (!props.todo) return;
  errorMsg.value = '';

  const trimmedTitle = title.value.trim();
  if (!trimmedTitle) {
    errorMsg.value = '标题不能为空';
    return;
  }

  let schedule: Schedule = { kind: 'none' };
  if (scheduleKind.value === 'all_day') {
    if (!startDate.value || !endDate.value || endDate.value < startDate.value) {
      errorMsg.value = '结束日期不能早于开始日期';
      return;
    }
    schedule = { kind: 'all_day', start_date: startDate.value, end_date: endDate.value };
  } else if (scheduleKind.value === 'timed') {
    const startMs = Date.parse(startDateTime.value);
    if (Number.isNaN(startMs)) {
      errorMsg.value = '请填写有效的开始时间';
      return;
    }
    const startSec = Math.floor(startMs / 1000);
    let endSec: number | null = null;
    if (endDateTime.value) {
      const endMs = Date.parse(endDateTime.value);
      if (Number.isNaN(endMs)) {
        errorMsg.value = '请填写有效的结束时间';
        return;
      }
      endSec = Math.floor(endMs / 1000);
      if (endSec <= startSec) {
        errorMsg.value = '结束时间必须晚于开始时间';
        return;
      }
    }
    if (kind.value === 'meeting' && endSec === null) {
      errorMsg.value = '会议必须设置结束时间（用于结束后自动完成）';
      return;
    }
    schedule = { kind: 'timed', start_at: startSec, end_at: endSec };
  } else if (kind.value === 'meeting') {
    errorMsg.value = '会议必须选择定时排期';
    return;
  }

  emit('save', {
    id: props.todo.id,
    title: trimmedTitle,
    notes: notes.value,
    kind: kind.value,
    important: important.value,
    urgent: urgent.value,
    schedule,
    remind_before_minutes: schedule.kind === 'timed' ? remindBefore.value : null,
  });
}
</script>

<template>
  <div
    v-if="todo"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/70 p-4 backdrop-blur-sm"
    @click.self="emit('close')"
  >
    <div class="w-full max-w-md rounded-2xl border border-white/15 bg-slate-900 p-4 shadow-2xl">
      <header class="mb-3 flex items-center justify-between border-b border-white/10 pb-2.5">
        <div class="flex items-center gap-2">
          <Video v-if="kind === 'meeting'" class="h-4 w-4 text-violet-300" />
          <Calendar v-else class="h-4 w-4 text-sky-400" />
          <h3 class="text-sm font-semibold text-slate-100">编辑待办</h3>
          <span
            v-if="isFromExternal"
            class="rounded bg-indigo-500/20 px-1.5 py-0.5 text-[10px] text-indigo-200"
          >
            外部来源同步
          </span>
        </div>
        <button
          type="button"
          class="rounded p-1 text-slate-400 hover:bg-white/10 hover:text-slate-100"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </header>

      <form class="space-y-3 text-xs" @submit.prevent="handleSave">
        <div>
          <label class="mb-1 block text-slate-400">标题</label>
          <input
            v-model="title"
            type="text"
            class="w-full rounded-lg border border-white/10 bg-slate-950/80 px-2.5 py-1.5 text-slate-100 outline-none focus:border-sky-400"
          />
        </div>

        <div class="grid grid-cols-2 gap-2">
          <div>
            <label class="mb-1 block text-slate-400">类型</label>
            <div class="flex rounded-lg bg-slate-950/80 p-0.5">
              <button
                type="button"
                class="flex-1 rounded-md py-1 transition"
                :class="kind === 'task' ? 'bg-sky-500/30 text-sky-100' : 'text-slate-400'"
                @click="kind = 'task'"
              >
                任务
              </button>
              <button
                type="button"
                class="flex-1 rounded-md py-1 transition"
                :class="kind === 'meeting' ? 'bg-violet-500/30 text-violet-100' : 'text-slate-400'"
                @click="kind = 'meeting'"
              >
                会议（自动完成）
              </button>
            </div>
          </div>

          <div>
            <label class="mb-1 block text-slate-400">四象限属性</label>
            <div class="flex gap-1.5">
              <button
                type="button"
                class="flex-1 rounded-lg border py-1 transition"
                :class="
                  important
                    ? 'border-rose-400/60 bg-rose-500/20 text-rose-200'
                    : 'border-white/10 bg-slate-950/60 text-slate-400'
                "
                @click="important = !important"
              >
                重要
              </button>
              <button
                type="button"
                class="flex-1 rounded-lg border py-1 transition"
                :class="
                  urgent
                    ? 'border-amber-400/60 bg-amber-500/20 text-amber-200'
                    : 'border-white/10 bg-slate-950/60 text-slate-400'
                "
                @click="urgent = !urgent"
              >
                紧急
              </button>
            </div>
          </div>
        </div>

        <div>
          <label class="mb-1 block text-slate-400">排期形态</label>
          <div class="flex rounded-lg bg-slate-950/80 p-0.5">
            <button
              type="button"
              :disabled="kind === 'meeting'"
              class="flex-1 rounded-md py-1 transition disabled:opacity-40"
              :class="scheduleKind === 'none' ? 'bg-sky-500/30 text-sky-100' : 'text-slate-400'"
              @click="scheduleKind = 'none'"
            >
              无排期
            </button>
            <button
              type="button"
              :disabled="kind === 'meeting'"
              class="flex-1 rounded-md py-1 transition disabled:opacity-40"
              :class="scheduleKind === 'all_day' ? 'bg-sky-500/30 text-sky-100' : 'text-slate-400'"
              @click="scheduleKind = 'all_day'"
            >
              全天
            </button>
            <button
              type="button"
              class="flex-1 rounded-md py-1 transition"
              :class="scheduleKind === 'timed' ? 'bg-sky-500/30 text-sky-100' : 'text-slate-400'"
              @click="scheduleKind = 'timed'"
            >
              定时
            </button>
          </div>
        </div>

        <div v-if="scheduleKind === 'all_day'" class="grid grid-cols-2 gap-2">
          <div>
            <label class="mb-1 block text-slate-400">开始日期</label>
            <input
              v-model="startDate"
              type="date"
              class="w-full rounded-lg border border-white/10 bg-slate-950/80 px-2 py-1 text-slate-100 outline-none focus:border-sky-400"
            />
          </div>
          <div>
            <label class="mb-1 block text-slate-400">结束日期</label>
            <input
              v-model="endDate"
              type="date"
              class="w-full rounded-lg border border-white/10 bg-slate-950/80 px-2 py-1 text-slate-100 outline-none focus:border-sky-400"
            />
          </div>
        </div>

        <div v-if="scheduleKind === 'timed'" class="space-y-2">
          <div class="grid grid-cols-2 gap-2">
            <div>
              <label class="mb-1 block text-slate-400">开始时间</label>
              <input
                v-model="startDateTime"
                type="datetime-local"
                class="w-full rounded-lg border border-white/10 bg-slate-950/80 px-2 py-1 text-slate-100 outline-none focus:border-sky-400"
              />
            </div>
            <div>
              <label class="mb-1 block text-slate-400">
                结束时间{{ kind === 'meeting' ? '（必填）' : '（可选）' }}
              </label>
              <input
                v-model="endDateTime"
                type="datetime-local"
                class="w-full rounded-lg border border-white/10 bg-slate-950/80 px-2 py-1 text-slate-100 outline-none focus:border-sky-400"
              />
            </div>
          </div>

          <div class="flex items-center gap-2">
            <Bell class="h-3.5 w-3.5 text-slate-400" />
            <span class="text-slate-400">提醒</span>
            <select
              v-model="remindBefore"
              class="flex-1 rounded-lg border border-white/10 bg-slate-950/80 px-2 py-1 text-slate-100 outline-none focus:border-sky-400"
            >
              <option v-for="opt in REMIND_OPTIONS" :key="String(opt.value)" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
          </div>
        </div>

        <div>
          <label class="mb-1 block text-slate-400">备注（本地保留，不会被外部同步覆盖）</label>
          <textarea
            v-model="notes"
            rows="3"
            placeholder="纯文本备注..."
            class="w-full resize-none rounded-lg border border-white/10 bg-slate-950/80 px-2.5 py-1.5 text-slate-100 placeholder-slate-500 outline-none focus:border-sky-400"
          />
        </div>

        <p v-if="errorMsg" class="rounded-lg bg-rose-500/15 px-2.5 py-1.5 text-rose-300">
          {{ errorMsg }}
        </p>

        <footer class="flex items-center justify-between border-t border-white/10 pt-3">
          <button
            type="button"
            class="flex items-center gap-1 rounded-lg px-2.5 py-1.5 text-rose-300 hover:bg-rose-500/15"
            @click="emit('delete', todo.id)"
          >
            <Trash2 class="h-3.5 w-3.5" />
            <span>删除</span>
          </button>

          <div class="flex gap-2">
            <button
              type="button"
              class="rounded-lg px-3 py-1.5 text-slate-300 hover:bg-white/10"
              @click="emit('close')"
            >
              取消
            </button>
            <button
              type="submit"
              class="rounded-lg bg-sky-500 px-3.5 py-1.5 font-medium text-slate-950 hover:bg-sky-400"
            >
              保存
            </button>
          </div>
        </footer>
      </form>
    </div>
  </div>
</template>
