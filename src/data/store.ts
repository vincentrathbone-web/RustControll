/*
 * Everything the admin app remembers, saved on this PC only (no sync).
 * Prototype: browser localStorage. Rust version: a JSON or SQLite file in %APPDATA%.
 */
import { Emitter } from '../engine/emitter';
import type { PeerInfo, PlatformAdditions, Wallpaper } from '../engine/types';

export interface Customer { id: string; name: string }

export interface Device {
  id: string; // 9 digits
  customerId: string;
  hostname: string | null;
  username: string | null;
  brand: string | null;
  model: string | null;
  osVersion: string | null;
  clientVersion: string | null;
  wallpaper: Wallpaper | null;
  infoUpdatedAt: string | null; // ISO
  addedAt: string; // ISO
}

export interface SessionRecord {
  id: string;
  deviceId: string;
  start: string; // ISO
  end: string | null; // ISO, null while running
  note: string;
}

export interface DataShape { version: 1; customers: Customer[]; devices: Device[]; sessions: SessionRecord[] }

export interface StorageLike { getItem(key: string): string | null; setItem(key: string, value: string): void }

export class MemoryStorage implements StorageLike {
  private m = new Map<string, string>();
  getItem(k: string) { return this.m.get(k) ?? null; }
  setItem(k: string, v: string) { this.m.set(k, v); }
}

export class DataError extends Error {}

const EMPTY = (): DataShape => ({ version: 1, customers: [], devices: [], sessions: [] });

export function cleanId(raw: string): string {
  return raw.replace(/[\s-]/g, '');
}

export function isValidId(raw: string): boolean {
  return /^\d{9}$/.test(cleanId(raw));
}

export class Store extends Emitter<{ changed: Record<string, never> }> {
  private data: DataShape = EMPTY();
  private seq = 0;

  constructor(private storage: StorageLike | null, private key = 'rustcontroll.data.v1') {
    super();
    this.load();
  }

  /* ----- persistence ----- */

  load(): void {
    try {
      const raw = this.storage?.getItem(this.key);
      if (!raw) { this.data = EMPTY(); return; }
      const parsed = JSON.parse(raw) as DataShape;
      this.data = parsed && parsed.version === 1 ? parsed : EMPTY();
    } catch {
      this.data = EMPTY();
    }
  }

  get isEmpty(): boolean {
    return this.data.customers.length === 0 && this.data.devices.length === 0;
  }

  replaceAll(data: DataShape): void {
    this.data = structuredClone(data);
    this.save();
  }

  snapshot(): DataShape {
    return structuredClone(this.data);
  }

  private save(): void {
    try { this.storage?.setItem(this.key, JSON.stringify(this.data)); } catch { /* storage full or blocked: keep working in memory */ }
    this.emit('changed', {});
  }

  private newId(prefix: string): string {
    this.seq += 1;
    return `${prefix}-${Date.now().toString(36)}-${this.seq.toString(36)}${Math.random().toString(36).slice(2, 6)}`;
  }

  /* ----- customers ----- */

  customers(): Customer[] {
    return [...this.data.customers].sort((a, b) => a.name.localeCompare(b.name));
  }

  customer(id: string): Customer | undefined {
    return this.data.customers.find((c) => c.id === id);
  }

  addCustomer(name: string): Customer {
    const clean = name.trim().replace(/\s+/g, ' ');
    if (!clean) throw new DataError('Type a customer name.');
    if (this.data.customers.some((c) => c.name.toLowerCase() === clean.toLowerCase())) throw new DataError(`"${clean}" is already in your list.`);
    const c = { id: this.newId('c'), name: clean };
    this.data.customers.push(c);
    this.save();
    return c;
  }

  /* ----- devices ----- */

  devices(customerId?: string): Device[] {
    return this.data.devices
      .filter((d) => !customerId || d.customerId === customerId)
      .sort((a, b) => (a.hostname ?? a.id).localeCompare(b.hostname ?? b.id));
  }

  device(id: string): Device | undefined {
    const clean = cleanId(id);
    return this.data.devices.find((d) => d.id === clean);
  }

  addDevice(rawId: string, customerId: string): Device {
    const id = cleanId(rawId);
    if (!/^\d{9}$/.test(id)) throw new DataError('A device ID has 9 digits.');
    if (!this.customer(customerId)) throw new DataError('Pick a customer.');
    const existing = this.device(id);
    if (existing) throw new DataError(`This device is already in your list${existing.hostname ? ` as ${existing.hostname}` : ''}.`);
    const d: Device = {
      id, customerId, hostname: null, username: null, brand: null, model: null, osVersion: null,
      clientVersion: null, wallpaper: null, infoUpdatedAt: null, addedAt: new Date().toISOString(),
    };
    this.data.devices.push(d);
    this.save();
    return d;
  }

  moveDevice(id: string, customerId: string): void {
    const d = this.device(id);
    if (!d || !this.customer(customerId)) throw new DataError('Device or customer not found.');
    d.customerId = customerId;
    this.save();
  }

  removeDevice(id: string): void {
    const clean = cleanId(id);
    this.data.devices = this.data.devices.filter((d) => d.id !== clean);
    this.save();
  }

  /** Called on every connect with what the client app reports. */
  updateDeviceInfo(id: string, info: PeerInfo, additions: PlatformAdditions, at = new Date()): void {
    const d = this.device(id);
    if (!d) return;
    d.hostname = info.hostname;
    d.username = info.username;
    d.clientVersion = info.version;
    d.brand = additions.brand;
    d.model = additions.model;
    d.osVersion = additions.osVersion;
    d.wallpaper = additions.wallpaper;
    d.infoUpdatedAt = at.toISOString();
    this.save();
  }

  /* ----- session log ----- */

  startSession(deviceId: string, at = new Date()): SessionRecord {
    const rec: SessionRecord = { id: this.newId('s'), deviceId: cleanId(deviceId), start: at.toISOString(), end: null, note: '' };
    this.data.sessions.push(rec);
    this.save();
    return rec;
  }

  endSession(sessionId: string, at = new Date()): SessionRecord | undefined {
    const rec = this.data.sessions.find((s) => s.id === sessionId);
    if (!rec || rec.end) return rec;
    rec.end = at.toISOString();
    this.save();
    return rec;
  }

  setNote(sessionId: string, note: string): void {
    const rec = this.data.sessions.find((s) => s.id === sessionId);
    if (!rec) return;
    rec.note = note.trim();
    this.save();
  }

  session(id: string): SessionRecord | undefined {
    return this.data.sessions.find((s) => s.id === id);
  }

  /** Newest first. */
  sessionsFor(deviceId: string): SessionRecord[] {
    const id = cleanId(deviceId);
    return this.data.sessions.filter((s) => s.deviceId === id).sort((a, b) => b.start.localeCompare(a.start));
  }

  /**
   * Finished sessions that started between `from` and `to` (both whole days, local time), oldest first.
   * customerId 'all' means every customer.
   */
  sessionsBetween(customerId: string | 'all', from: Date, to: Date): SessionRecord[] {
    const start = new Date(from.getFullYear(), from.getMonth(), from.getDate()).getTime();
    const end = new Date(to.getFullYear(), to.getMonth(), to.getDate() + 1).getTime();
    const deviceIds = new Set(this.data.devices.filter((d) => customerId === 'all' || d.customerId === customerId).map((d) => d.id));
    return this.data.sessions
      .filter((s) => s.end && deviceIds.has(s.deviceId))
      .filter((s) => { const t = new Date(s.start).getTime(); return t >= start && t < end; })
      .sort((a, b) => a.start.localeCompare(b.start));
  }
}

/** Whole minutes, rounded up (for invoicing). A running session counts up to now. */
export function durationMinutes(rec: SessionRecord, now = new Date()): number {
  const ms = new Date(rec.end ?? now.toISOString()).getTime() - new Date(rec.start).getTime();
  return ms <= 0 ? 0 : Math.ceil(ms / 60_000);
}

export function formatMinutes(min: number): string {
  if (min < 60) return `${min} min`;
  const h = Math.floor(min / 60);
  const m = min % 60;
  return m ? `${h} h ${m} min` : `${h} h`;
}
