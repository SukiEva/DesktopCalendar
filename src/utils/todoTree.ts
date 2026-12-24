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

export function scheduleSortKey(todo: Todo): number {
  if (todo.schedule.kind === 'timed') return todo.schedule.start_at;
  if (todo.schedule.kind === 'all_day') {
    const s = todo.schedule.start_date;
    const y = Number(s.slice(0, 4));
    const m = Number(s.slice(5, 7));
    const d = Number(s.slice(8, 10));
    return Math.floor(new Date(y, m - 1, d).getTime() / 1000);
  }
  return Number.MAX_SAFE_INTEGER;
}

export function sortSubtasks(items: Todo[]): Todo[] {
  if (items.length <= 1) return [...items];
  const keys = new Map<string, number>();
  for (const item of items) {
    keys.set(item.id, scheduleSortKey(item));
  }
  return [...items].sort((a, b) => {
    const aDone = a.completed_at !== null ? 1 : 0;
    const bDone = b.completed_at !== null ? 1 : 0;
    if (aDone !== bDone) return aDone - bDone;
    const ka = keys.get(a.id) ?? Number.MAX_SAFE_INTEGER;
    const kb = keys.get(b.id) ?? Number.MAX_SAFE_INTEGER;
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

export function buildSubtreeStatsMap(
  childrenMap: Map<string, Todo[]>,
): Map<string, SubtreeStats> {
  const memo = new Map<string, SubtreeStats>();
  const visiting = new Set<string>();

  function compute(id: string): SubtreeStats {
    const cached = memo.get(id);
    if (cached) return cached;
    if (visiting.has(id)) return { completed: 0, total: 0 };
    visiting.add(id);

    const kids = childrenMap.get(id);
    let completed = 0;
    let total = 0;
    if (kids) {
      for (const kid of kids) {
        total += 1;
        if (kid.completed_at !== null) completed += 1;
        const sub = compute(kid.id);
        completed += sub.completed;
        total += sub.total;
      }
    }

    visiting.delete(id);
    const result = { completed, total };
    memo.set(id, result);
    return result;
  }

  for (const parentId of childrenMap.keys()) {
    compute(parentId);
  }
  return memo;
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
