import { createContext } from 'preact';
import { useContext, useEffect, useReducer } from 'preact/hooks';
import type { Store } from '../data/store';
import type { AdminEngine } from '../engine/admin';
import type { World } from '../engine/world';
import type { SessionManager } from './sessions';

export interface AdminCtx {
  world: World;
  engine: AdminEngine;
  store: Store;
  sessions: SessionManager;
}

export const Ctx = createContext<AdminCtx | null>(null);

export function useAdmin(): AdminCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error('Admin context missing');
  return c;
}

/** Re-render when saved data, presence or sessions change. */
export function useLive(): void {
  const { store, engine, sessions } = useAdmin();
  const [, dispatch] = useReducer((n: number) => n + 1, 0);
  useEffect(() => {
    const bump = () => dispatch(undefined);
    const offs = [store.on('changed', bump), engine.onPresence(bump), sessions.on('changed', bump)];
    return () => offs.forEach((f) => f());
  }, [store, engine, sessions]);
}

/** Re-render every second (timers). */
export function useTick(active = true): number {
  const [n, dispatch] = useReducer((x: number) => x + 1, 0);
  useEffect(() => {
    if (!active) return;
    const h = setInterval(() => dispatch(undefined), 1000);
    return () => clearInterval(h);
  }, [active]);
  return n;
}
