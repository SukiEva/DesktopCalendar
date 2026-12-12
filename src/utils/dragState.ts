import { ref } from 'vue';

/**
 * Shared drag state fallback for WKWebView / WebView2 where custom
 * DataTransfer MIME types can be stripped between dragstart and drop.
 */
export const activeDragTodoId = ref<string | null>(null);

export function beginTodoDrag(e: DragEvent, todoId: string) {
  activeDragTodoId.value = todoId;
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = 'move';
    try {
      e.dataTransfer.setData('text/todo-id', todoId);
      e.dataTransfer.setData('text/plain', todoId);
    } catch {
      // Some WebView environments restrict setData; activeDragTodoId handles it.
    }
  }
}

export function readDraggedTodoId(e: DragEvent): string | null {
  const fromCustom = e.dataTransfer?.getData('text/todo-id');
  if (fromCustom) return fromCustom;
  const fromPlain = e.dataTransfer?.getData('text/plain');
  if (fromPlain) return fromPlain;
  return activeDragTodoId.value;
}

export function clearTodoDrag() {
  activeDragTodoId.value = null;
}

export function isLeavingContainer(e: DragEvent): boolean {
  const current = e.currentTarget as HTMLElement | null;
  const related = e.relatedTarget as Node | null;
  return !current || !related || !current.contains(related);
}
