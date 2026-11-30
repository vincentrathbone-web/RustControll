import { FAST_TIMING, type Timing } from '../src/engine/types';

export async function waitFor(cond: () => boolean, timeoutMs = 3000, what = 'condition'): Promise<void> {
  const start = Date.now();
  while (!cond()) {
    if (Date.now() - start > timeoutMs) throw new Error(`Timed out waiting for ${what}`);
    await new Promise((r) => setTimeout(r, 5));
  }
}

export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export function fast(over: Partial<Timing> = {}): Timing {
  return { ...FAST_TIMING, ...over };
}

/** In-memory stand-in for BroadcastChannel so two Networks can talk like two browser tabs. */
export class FakeChannelHub {
  private members = new Set<FakeChannel>();
  create(): FakeChannel {
    const ch = new FakeChannel(this);
    this.members.add(ch);
    return ch;
  }
  post(from: FakeChannel, data: unknown) {
    for (const m of this.members) {
      if (m !== from) queueMicrotask(() => m.onmessage?.({ data } as MessageEvent));
    }
  }
  remove(ch: FakeChannel) { this.members.delete(ch); }
}

export class FakeChannel {
  onmessage: ((ev: MessageEvent) => void) | null = null;
  constructor(private hub: FakeChannelHub) {}
  postMessage(data: unknown) { this.hub.post(this, structuredClone(data)); }
  close() { this.hub.remove(this); }
}
