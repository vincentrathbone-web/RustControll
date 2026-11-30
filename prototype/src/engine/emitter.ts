/** Tiny typed event emitter. */
export class Emitter<E extends object> {
  private handlers = new Map<keyof E, Set<(payload: never) => void>>();

  on<K extends keyof E>(event: K, fn: (payload: E[K]) => void): () => void {
    let set = this.handlers.get(event);
    if (!set) { set = new Set(); this.handlers.set(event, set); }
    set.add(fn as (payload: never) => void);
    return () => set!.delete(fn as (payload: never) => void);
  }

  /** Listen to every event (used by tests and the session log). */
  onAny(fn: <K extends keyof E>(event: K, payload: E[K]) => void): () => void {
    this.anyHandlers.add(fn);
    return () => this.anyHandlers.delete(fn);
  }
  private anyHandlers = new Set<<K extends keyof E>(event: K, payload: E[K]) => void>();

  protected emit<K extends keyof E>(event: K, payload: E[K]): void {
    this.handlers.get(event)?.forEach((fn) => (fn as (p: E[K]) => void)(payload));
    this.anyHandlers.forEach((fn) => fn(event, payload));
  }
}
