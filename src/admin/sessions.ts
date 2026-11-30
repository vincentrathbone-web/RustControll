/*
 * Keeps the open session tabs: chat, transfers, folders, and writes the session log.
 * Screens read from here; the Rust version gets the same job in a SessionManager struct.
 */
import type { Store } from '../data/store';
import type { AdminEngine, Session } from '../engine/admin';
import { Emitter } from '../engine/emitter';
import type { FileEntry, RemoteScene, SessionEvents } from '../engine/types';

export interface ChatMsg { from: 'me' | 'them'; text: string; at: number }

export interface Transfer {
  id: number;
  name: string;
  direction: 'send' | 'receive';
  total: number;
  done: number;
  speed: number;
  status: 'running' | 'done' | 'error';
  err?: string;
}

export interface Folder { path: string; entries: FileEntry[]; error: string | null }

export class Tab {
  session!: Session;
  chat: ChatMsg[] = [];
  unread = 0;
  transfers: Transfer[] = [];
  recordId: string | null = null;
  connectedAt: number | null = null;
  view: 'remote' | 'files' = 'remote';
  chatOpen = false;
  msgbox: SessionEvents['msgbox'] | null = null;
  scene: RemoteScene | null = null;
  local: Folder;
  remote: Folder | null = null;
  private off: (() => void)[] = [];

  constructor(readonly peerId: string, localHome: string) {
    this.local = { path: localHome, entries: [], error: null };
  }

  attach(session: Session, handlers: (tab: Tab, s: Session) => (() => void)[]): void {
    this.detach();
    this.session = session;
    this.off = handlers(this, session);
  }

  detach(): void {
    this.off.forEach((f) => f());
    this.off = [];
  }
}

export class SessionManager extends Emitter<{ changed: Record<string, never>; ended: { peerId: string; recordId: string | null } }> {
  tabs: Tab[] = [];
  activeId: string | null = null;

  constructor(private engine: AdminEngine, private store: Store) {
    super();
  }

  get active(): Tab | null {
    return this.tabs.find((t) => t.peerId === this.activeId) ?? null;
  }

  tab(peerId: string): Tab | undefined {
    return this.tabs.find((t) => t.peerId === peerId);
  }

  /** Double-click on a device: open its tab (or switch to it) and connect. */
  open(peerId: string, view: 'remote' | 'files' = 'remote'): Tab {
    let tab = this.tab(peerId);
    if (!tab) {
      tab = new Tab(peerId, this.engine.setup.localHome);
      this.tabs.push(tab);
      this.connect(tab);
    } else if (['denied', 'offline', 'no-answer', 'closed'].includes(tab.session.state)) {
      this.connect(tab);
    }
    tab.view = view;
    this.select(peerId);
    return tab;
  }

  select(peerId: string): void {
    this.activeId = peerId;
    const t = this.tab(peerId);
    if (t && t.chatOpen) t.unread = 0;
    this.changed();
  }

  retry(peerId: string): void {
    const t = this.tab(peerId);
    if (t) { this.connect(t); this.changed(); }
  }

  /** Disconnect button, or closing the tab. */
  close(peerId: string): void {
    const t = this.tab(peerId);
    if (!t) return;
    if (t.session.state === 'closed' || ['denied', 'offline', 'no-answer'].includes(t.session.state)) this.removeTab(t);
    else t.session.close(); // close_success handler removes the tab and logs the session
  }

  setView(peerId: string, view: 'remote' | 'files'): void {
    const t = this.tab(peerId);
    if (!t) return;
    t.view = view;
    if (view === 'files' && t.session.state === 'connected') this.loadFolders(t);
    this.changed();
  }

  toggleChat(peerId: string): void {
    const t = this.tab(peerId);
    if (!t) return;
    t.chatOpen = !t.chatOpen;
    if (t.chatOpen) t.unread = 0;
    this.changed();
  }

  sendChat(peerId: string, text: string): boolean {
    const t = this.tab(peerId);
    if (!t || !t.session.sendChat(text)) return false;
    t.chat.push({ from: 'me', text: text.trim(), at: Date.now() });
    this.changed();
    return true;
  }

  openLocal(peerId: string, path: string): void {
    const t = this.tab(peerId);
    if (!t) return;
    const entries = t.session.readLocalDir(path);
    t.local = entries ? { path, entries, error: null } : { ...t.local, error: 'Folder not found' };
    this.changed();
  }

  openRemote(peerId: string, path: string): void {
    const t = this.tab(peerId);
    if (!t) return;
    t.session.readRemoteDir(path)
      .then((entries) => { t.remote = { path, entries, error: null }; })
      .catch((e: Error) => { t.remote = { path: t.remote?.path ?? path, entries: t.remote?.entries ?? [], error: e.message }; })
      .finally(() => this.changed());
  }

  sendFile(peerId: string, name: string): void {
    const t = this.tab(peerId);
    if (!t || !t.remote) return;
    const entry = t.local.entries.find((e) => e.name === name);
    const id = t.session.sendFile(t.local.path, name, t.remote.path);
    t.transfers.unshift({ id, name, direction: 'send', total: entry?.size ?? 0, done: 0, speed: 0, status: 'running' });
    this.changed();
  }

  receiveFile(peerId: string, name: string): void {
    const t = this.tab(peerId);
    if (!t || !t.remote) return;
    const entry = t.remote.entries.find((e) => e.name === name);
    const id = t.session.receiveFile(t.remote.path, name, t.local.path);
    t.transfers.unshift({ id, name, direction: 'receive', total: entry?.size ?? 0, done: 0, speed: 0, status: 'running' });
    this.changed();
  }

  /* ----- internals ----- */

  private connect(tab: Tab): void {
    tab.msgbox = null;
    tab.scene = null;
    tab.attach(this.engine.connect(tab.peerId), (t, s) => this.listen(t, s));
    if (tab.session.state === 'offline') tab.msgbox = { type: 'offline', title: 'Device is offline', text: 'This device is not connected to your server right now. Ask the customer to open the app.', retry: true };
  }

  private listen(t: Tab, s: Session): (() => void)[] {
    return [
      s.on('msgbox', (m) => { t.msgbox = m; this.changed(); }),
      s.on('state', ({ state }) => { if (state === 'connected') t.msgbox = null; this.changed(); }),
      s.on('on_connected', ({ resumed }) => {
        if (!resumed || !t.recordId) {
          t.recordId = this.store.startSession(t.peerId).id;
          t.connectedAt = Date.now();
        }
        if (s.peerInfo && s.additions) this.store.updateDeviceInfo(t.peerId, s.peerInfo, s.additions);
        if (t.view === 'files') this.loadFolders(t);
        this.changed();
      }),
      s.on('on_rgba', (scene) => { t.scene = scene; this.changed(); }),
      s.on('set_permission', () => this.changed()),
      s.on('new_message', ({ text }) => {
        t.chat.push({ from: 'them', text, at: Date.now() });
        if (!t.chatOpen || this.activeId !== t.peerId) t.unread += 1;
        t.chatOpen = true;
        this.changed();
      }),
      s.on('job_progress', (p) => {
        const tr = t.transfers.find((x) => x.id === p.id);
        if (tr) { tr.done = p.finishedSize; tr.total = p.totalSize; tr.speed = p.speed; }
        this.changed();
      }),
      s.on('job_done', ({ id }) => {
        const tr = t.transfers.find((x) => x.id === id);
        if (tr) { tr.status = 'done'; tr.done = tr.total; }
        this.changed();
      }),
      s.on('job_error', ({ id, err }) => {
        const tr = t.transfers.find((x) => x.id === id);
        if (tr) { tr.status = 'error'; tr.err = err; }
        this.changed();
      }),
      s.on('update_folder_files', ({ isRemote, path, entries }) => {
        if (isRemote) t.remote = { path, entries, error: null };
        else t.local = { path, entries, error: null };
        this.changed();
      }),
      s.on('close_success', () => {
        const recordId = t.recordId;
        if (recordId) this.store.endSession(recordId);
        this.removeTab(t);
        this.emit('ended', { peerId: t.peerId, recordId });
      }),
    ];
  }

  private loadFolders(t: Tab): void {
    this.openLocal(t.peerId, t.local.path);
    const username = t.session.peerInfo?.username;
    if (!t.remote && username) this.openRemote(t.peerId, `C:\\Users\\${username}\\Desktop`);
  }

  private removeTab(t: Tab): void {
    t.detach();
    this.tabs = this.tabs.filter((x) => x !== t);
    if (this.activeId === t.peerId) this.activeId = this.tabs[0]?.peerId ?? null;
    this.changed();
  }

  private changed(): void {
    this.emit('changed', {});
  }
}
