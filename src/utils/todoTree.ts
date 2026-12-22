import type { Todo } from '@/types/domain';

export interface SubtreeStats {
  completed: number;
  total: number;
}

export interface ParentOption {
  id: string;
  title: string;
  depth: number;
}

function scheduleSortKey(todo: Todo): number {
  if (todo.schedule.kind === 'timed') return todo.schedule.start_at;
  if (todo.schedule.kind === 'all_day') {
    return Math.floor(new Date(`${todo.schedule.start_date}T00:00:00`).getTime() / 1000);
  }
  return Number.MAX_SAFE_INTEGER;
}

export function sortSubtasks(items: Todo[]): Todo[] {
  return [...items].sort((a, b) => {
    const aDone = a.completed_at !== null ? 1 : 0;
    const bDone = b.completed_at !== null ? 1 : 0;
    if (aDone !== bDone) return aDone - bDone;
    const ka = scheduleSortKey(a);
    const kb = scheduleSortKey(b);
    if (ka !== kb) return ka - kb;
    return b.created_at - a.created_at;
  });
}

export function buildChildrenMap(todos: Todo[]): Map<string, Todo[]> {
  const map = new Map<string, Todo[]>();
  for (const todo of todos) {
    if (!todo.parent_id) continue;
    const list = map.get(todo.parent_id);
    if (list) {
      list.push(todo);
    } else {
      map.set(todo.parent_id, [todo]);
    }
  }
  for (const [key, list] of map.entries()) {
    map.set(key, sortSubtasks(list));
  }
  return map;
}

export function getSubtreeStats(
  id: string,
  childrenMap: Map<string, Todo[]>,
): SubtreeStats {
  let completed = 0;
  let total = 0;
  const visited = new Set<string>([id]);
  const stack = [...(childrenMap.get(id) ?? [])];
  while (stack.length > 0) {
    const item = stack.pop()!;
    if (visited.has(item.id)) continue;
    visited.add(item.id);
    total += 1;
    if (item.completed_at !== null) completed += 1;
    const kids = childrenMap.get(item.id);
    if (kids) {
      for (const kid of kids) stack.push(kid);
    }
  }
  return { completed, total };
}

export function getDescendantIds(todos: Todo[], rootId: string): Set<string> {
  const childrenMap = buildChildrenMap(todos);
  const result = new Set<string>();
  const stack = [...(childrenMap.get(rootId) ?? [])];
  while (stack.length > 0) {
    const item = stack.pop()!;
    if (result.has(item.id)) continue;
    result.add(item.id);
    const kids = childrenMap.get(item.id);
    if (kids) {
      for (const kid of kids) stack.push(kid);
    }
  }
  return result;
}

export function getAncestorTitles(todosById: Map<string, Todo>, todo: Todo): string[] {
  const titles: string[] = [];
  const visited = new Set<string>([todo.id]);
  let cursor = todo.parent_id;
  while (cursor && !visited.has(cursor)) {
    visited.add(cursor);
    const parent = todosById.get(cursor);
    if (!parent) break;
    titles.unshift(parent.title);
    cursor = parent.parent_id;
  }
  return titles;
}

export function buildParentOptions(
  todos: Todo[],
  excludeId?: string | null,
): ParentOption[] {
  const excluded = new Set<string>();
  if (excludeId) {
    excluded.add(excludeId);
    for (const desc of getDescendantIds(todos, excludeId)) {
      excluded.add(desc);
    }
  }

  const byId = new Map(todos.map((t) => [t.id, t]));
  const childrenMap = buildChildrenMap(todos);
  const roots = sortSubtasks(
    todos.filter((t) => !t.parent_id || !byId.has(t.parent_id)),
  );

  const options: ParentOption[] = [];
  const visited = new Set<string>();

  function walk(node: Todo, depth: number) {
    if (visited.has(node.id) || excluded.has(node.id)) return;
    visited.add(node.id);
    options.push({ id: node.id, title: node.title, depth });
    const kids = childrenMap.get(node.id) ?? [];
    for (const kid of kids) {
      walk(kid, depth + 1);
    }
  }

  for (const root of roots) {
    walk(root, 0);
  }
  return options;
}

export function hasMatchingDescendant(
  id: string,
  childrenMap: Map<string, Todo[]>,
  predicate: (todo: Todo) => boolean,
): boolean {
  const visited = new Set<string>([id]);
  const stack = [...(childrenMap.get(id) ?? [])];
  while (stack.length > 0) {
    const item = stack.pop()!;
    if (visited.has(item.id)) continue;
    visited.add(item.id);
    if (predicate(item)) return true;
    const kids = childrenMap.get(item.id);
    if (kids) {
      for (const kid of kids) stack.push(kid);
    }
  }
  return false;
}
