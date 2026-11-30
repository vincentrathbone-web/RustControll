/*
 * Pretend network: plays the part of RustDesk's ID server (hbbs) and relay (hbbr).
 * - Endpoints in the same page talk in memory (simulated customers, unit tests).
 * - With a BroadcastChannel, separate browser tabs talk too (admin app + client app).
 * Presence works like RustDesk: a heartbeat every regIntervalMs, offline after regTimeoutMs.
 */
import type { DeviceId, Timing } from './types';
import type { Wire } from './wire';

export type Handler = (from: string, msg: Wire) => void;

interface ChannelLike {
  postMessage(data: unknown): void;
  onmessage: ((ev: MessageEvent) => void) | null;
  close(): void;
}

type BusMsg =
  | { k: 'msg'; from: string; to: string; msg: Wire }
  | { k: 'presence'; id: string }
  | { k: 'gone'; id: string }
  | { k: 'query' };

export class Network {
  private local = new Map<string, Handler>();
  private remoteSeen = new Map<string, number>();
  private cut = new Set<string>();
  private listeners = new Set<() => void>();
  private timers: ReturnType<typeof setInterval>[] = [];

  constructor(public timing: Timing, private channel: ChannelLike | null = null, private now: () => number = () => Date.now()) {
    if (channel) {
      channel.onmessage = (ev) => this.onBus(ev.data as BusMsg);
      this.timers.push(setInterval(() => this.heartbeat(), timing.regIntervalMs));
      this.timers.push(setInterval(() => this.changed(), Math.max(50, Math.floor(timing.regTimeoutMs / 3))));
      channel.postMessage({ k: 'query' } satisfies BusMsg);
    }
  }

  static withBroadcast(timing: Timing, name = 'rustcontroll-net'): Network {
    const ch = typeof BroadcastChannel !== 'undefined' ? new BroadcastChannel(name) : null;
    return new Network(timing, ch as ChannelLike | null);
  }

  /** Put an endpoint on the network (the app has started and registered with the ID server). */
  register(id: string, handler: Handler): () => void {
    this.local.set(id, handler);
    this.channel?.postMessage({ k: 'presence', id } satisfies BusMsg);
    this.changed();
    return () => this.unregister(id);
  }

  unregister(id: string): void {
    if (!this.local.delete(id)) return;
    this.channel?.postMessage({ k: 'gone', id } satisfies BusMsg);
    this.changed();
  }

  isOnline(id: DeviceId): boolean {
    if (this.cut.has(id)) return false;
    if (this.local.has(id)) return true;
    const seen = this.remoteSeen.get(id);
    return seen !== undefined && this.now() - seen < this.timing.regTimeoutMs;
  }

  /** IDs heard from other tabs (used to list client apps that are open). */
  remoteIds(): string[] {
    return [...this.remoteSeen.keys()].filter((id) => this.isOnline(id));
  }

  /** Test helper: pretend the device lost its internet connection (true) or got it back (false). */
  setCut(id: string, isCut: boolean): void {
    if (isCut) this.cut.add(id); else this.cut.delete(id);
    this.changed();
  }

  /** Called whenever someone's online status may have changed. */
  onChange(fn: () => void): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  /** Send a message. Returns false when the other side can't be reached. */
  send(from: string, to: string, msg: Wire): boolean {
    if (this.cut.has(to) || this.cut.has(from)) return false;
    const target = this.local.get(to);
    if (target) {
      setTimeout(() => {
        if (this.cut.has(to) || this.cut.has(from)) return;
        this.local.get(to)?.(from, msg);
      }, this.timing.latencyMs);
      return true;
    }
    if (this.channel && this.isOnline(to)) {
      this.channel.postMessage({ k: 'msg', from, to, msg } satisfies BusMsg);
      return true;
    }
    return false;
  }

  dispose(): void {
    this.timers.forEach(clearInterval);
    for (const id of [...this.local.keys()]) this.unregister(id);
    this.channel?.close();
  }

  private heartbeat(): void {
    for (const id of this.local.keys()) {
      if (!this.cut.has(id)) this.channel?.postMessage({ k: 'presence', id } satisfies BusMsg);
    }
  }

  private onBus(m: BusMsg): void {
    if (m.k === 'presence') { this.remoteSeen.set(m.id, this.now()); this.changed(); }
    else if (m.k === 'gone') { this.remoteSeen.delete(m.id); this.changed(); }
    else if (m.k === 'query') this.heartbeat();
    else if (m.k === 'msg') {
      const target = this.local.get(m.to);
      if (target && !this.cut.has(m.to)) setTimeout(() => target(m.from, m.msg), this.timing.latencyMs);
    }
  }

  private changed(): void {
    this.listeners.forEach((fn) => fn());
  }
}
