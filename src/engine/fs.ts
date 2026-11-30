/* Pretend Windows file system (folders keyed by full path). */
import type { FileEntry } from './types';

export class FakeFs {
  private dirs = new Map<string, FileEntry[]>();

  constructor(seed: Record<string, FileEntry[]> = {}) {
    for (const [path, entries] of Object.entries(seed)) this.dirs.set(norm(path), entries.map((e) => ({ ...e })));
  }

  exists(path: string): boolean {
    return this.dirs.has(norm(path));
  }

  list(path: string): FileEntry[] | null {
    const entries = this.dirs.get(norm(path));
    if (!entries) return null;
    return [...entries].sort((a, b) => (a.isDir === b.isDir ? a.name.localeCompare(b.name) : a.isDir ? -1 : 1));
  }

  find(dir: string, name: string): FileEntry | null {
    return this.dirs.get(norm(dir))?.find((e) => e.name.toLowerCase() === name.toLowerCase()) ?? null;
  }

  /** Add or replace a file. Creates the folder if needed. */
  put(dir: string, entry: FileEntry): void {
    const key = norm(dir);
    const list = this.dirs.get(key) ?? [];
    const i = list.findIndex((e) => e.name.toLowerCase() === entry.name.toLowerCase());
    if (i >= 0) list[i] = { ...entry }; else list.push({ ...entry });
    this.dirs.set(key, list);
  }
}

export function norm(path: string): string {
  return path.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
}

export function joinPath(dir: string, name: string): string {
  return dir.replace(/\\+$/, '') + '\\' + name;
}

export function parentPath(path: string): string | null {
  const trimmed = path.replace(/\\+$/, '');
  const i = trimmed.lastIndexOf('\\');
  if (i <= 2) return trimmed.length > 3 ? trimmed.slice(0, 3) : null; // "C:\"
  return trimmed.slice(0, i);
}
