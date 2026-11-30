/*
 * Admin side engine: what runs on your PC.
 * `connect(id)` returns a Session that emits RustDesk-style events (see types.ts SessionEvents).
 */
import { Emitter } from './emitter';
import { FakeFs } from './fs';
import type { Network } from './network';
import type {
  DisplayInfo, FileEntry, MsgboxType, PeerInfo, Permissions, PlatformAdditions, RemoteScene, SessionEvents, SessionState,
} from './types';
import type { Wire } from './wire';

export interface AdminSetup {
  companyName: string;
  localFs: FakeFs;
  localHome: string;
}

export class AdminEngine {
  readonly id: string;
  private sessions = new Map<string, Session>();
  private jobSeq = 1;
  private unregister: () => void;

  constructor(readonly net: Network, readonly setup: AdminSetup) {
    this.id = 'admin-' + Math.random().toString(36).slice(2, 10);
    this.unregister = net.register(this.id, (from, msg) => this.sessions.get(from)?.handle(msg));
  }

  isOnline(peerId: string): boolean {
    return this.net.isOnline(peerId);
  }

  onPresence(fn: () => void): () => void {
    return this.net.onChange(fn);
  }

  /** Open (or return the already open) session with a device. */
  connect(peerId: string): Session {
    const existing = this.sessions.get(peerId);
    if (existing && existing.state !== 'closed' && existing.state !== 'denied' && existing.state !== 'offline' && existing.state !== 'no-answer') {
      return existing;
    }
    const s = new Session(this, peerId, () => this.sessions.delete(peerId));
    this.sessions.set(peerId, s);
    s.start();
    return s;
  }

  session(peerId: string): Session | undefined {
    return this.sessions.get(peerId);
  }

  readLocalDir(path: string): FileEntry[] | null {
    return this.setup.localFs.list(path);
  }

  nextJobId(): number {
    return this.jobSeq++;
  }

  dispose(): void {
    for (const s of this.sessions.values()) s.close();
    this.unregister();
  }
}

interface Job { id: number; timer: ReturnType<typeof setInterval> | null; onCancel: () => void }

export class Session extends Emitter<SessionEvents> {
  state: SessionState = 'connecting';
  readonly sid: string;
  peerInfo: PeerInfo | null = null;
  additions: PlatformAdditions | null = null;
  displays: DisplayInfo[] = [];
  permissions: Permissions = { keyboard: false, file: false, clipboard: false };
  currentDisplay = 0;
  delayMs = 0;
  lastScene: RemoteScene | null = null;
  /** Latest message box, so a screen that starts listening late can still show it. */
  lastMsgbox: SessionEvents['msgbox'] | null = null;
  private timers = new Set<ReturnType<typeof setTimeout>>();
  private stopWatching: (() => void) | null = null;
  private sawOffline = false;
  private reqSeq = 1;
  private pendingDirs = new Map<number, { resolve: (e: FileEntry[]) => void; reject: (err: Error) => void }>();
  private pendingGets = new Map<number, { localDir: string }>();
  private jobs = new Map<number, Job>();

  constructor(private engine: AdminEngine, readonly peerId: string, private onEnd: () => void) {
    super();
    this.sid = Math.random().toString(36).slice(2, 12);
  }

  private get net(): Network { return this.engine.net; }
  private get t() { return this.engine.net.timing; }

  start(): void {
    this.stopWatching = this.net.onChange(() => this.onPresenceChange());
    if (!this.net.isOnline(this.peerId)) {
      this.fail('offline', 'Device is offline', 'This device is not connected to your server right now. Ask the customer to open the app.');
      return;
    }
    this.setState('connecting');
    this.msg('connecting', 'Connecting', 'Contacting the device…');
    this.net.send(this.engine.id, this.peerId, { t: 'connect', sid: this.sid, from: this.engine.setup.companyName, resume: false });
    this.setState('waiting');
    this.msg('waiting', 'Waiting for the customer', 'The customer needs to click Accept on their screen.');
    this.armAcceptTimeout();
  }

  /* ----- actions from the session screen ----- */

  sendChat(text: string): boolean {
    if (this.state !== 'connected' || !text.trim()) return false;
    return this.net.send(this.engine.id, this.peerId, { t: 'chat', text: text.trim() });
  }

  switchDisplay(display: number): void {
    if (this.state !== 'connected') return;
    this.net.send(this.engine.id, this.peerId, { t: 'switch_display', display });
  }

  ctrlAltDel(): boolean {
    if (!this.needsKeyboard()) return false;
    return this.net.send(this.engine.id, this.peerId, { t: 'ctrl_alt_del' });
  }

  restartRemoteDevice(): boolean {
    if (!this.needsKeyboard()) return false;
    return this.net.send(this.engine.id, this.peerId, { t: 'restart' });
  }

  sendClipboard(content: string): boolean {
    if (this.state !== 'connected' || !this.permissions.clipboard) return false;
    return this.net.send(this.engine.id, this.peerId, { t: 'clipboard', content });
  }

  readLocalDir(path: string): FileEntry[] | null {
    const entries = this.engine.readLocalDir(path);
    if (entries) this.emit('update_folder_files', { isRemote: false, path, entries });
    return entries;
  }

  readRemoteDir(path: string): Promise<FileEntry[]> {
    return new Promise((resolve, reject) => {
      if (this.state !== 'connected') { reject(new Error('Not connected')); return; }
      const reqId = this.reqSeq++;
      this.pendingDirs.set(reqId, { resolve, reject });
      if (!this.net.send(this.engine.id, this.peerId, { t: 'read_dir', reqId, path })) {
        this.pendingDirs.delete(reqId);
        reject(new Error('Connection lost'));
      }
    });
  }

  /** Copy a file from this PC to the remote PC. Returns the job id. */
  sendFile(localDir: string, name: string, remoteDir: string): number {
    const id = this.engine.nextJobId();
    const entry = this.engine.setup.localFs.find(localDir, name);
    if (!entry || entry.isDir) { this.later(() => this.emit('job_error', { id, err: 'File not found on this PC', fileNum: 0 })); return id; }
    if (this.state !== 'connected' || !this.permissions.file) {
      this.later(() => this.emit('job_error', { id, err: 'The customer has turned off file access', fileNum: 0 }));
      return id;
    }
    this.runTransfer(id, entry.size, () => {
      const done = { ...entry, modified: new Date().toISOString() };
      this.net.send(this.engine.id, this.peerId, { t: 'file_put', jobId: id, dir: remoteDir, entry: done });
      this.emit('job_done', { id, fileNum: 0 });
      this.readRemoteDir(remoteDir).then((entries) => this.emit('update_folder_files', { isRemote: true, path: remoteDir, entries })).catch(() => {});
    });
    return id;
  }

  /** Copy a file from the remote PC to this PC. Returns the job id. */
  receiveFile(remoteDir: string, name: string, localDir: string): number {
    const id = this.engine.nextJobId();
    if (this.state !== 'connected' || !this.permissions.file) {
      this.later(() => this.emit('job_error', { id, err: 'The customer has turned off file access', fileNum: 0 }));
      return id;
    }
    this.pendingGets.set(id, { localDir });
    this.net.send(this.engine.id, this.peerId, { t: 'file_get', jobId: id, dir: remoteDir, name });
    return id;
  }

  cancelJob(id: number): void {
    const job = this.jobs.get(id);
    if (!job) return;
    job.onCancel();
  }

  close(): void {
    if (this.state === 'closed') return;
    if (this.state === 'connected' || this.state === 'waiting') this.net.send(this.engine.id, this.peerId, { t: 'close' });
    this.end('you');
  }

  /* ----- messages from the client ----- */

  handle(msg: Wire): void {
    switch (msg.t) {
      case 'accepted': {
        if (msg.sid !== this.sid) return;
        this.clearTimers();
        this.peerInfo = msg.peerInfo;
        this.additions = msg.additions;
        this.displays = msg.displays;
        this.permissions = { ...msg.permissions };
        this.sawOffline = false;
        this.emit('set_peer_info', msg.peerInfo);
        this.emit('set_platform_additions', msg.additions);
        this.emit('set_displays', msg.displays);
        (Object.keys(this.permissions) as (keyof Permissions)[]).forEach((name) => this.emit('set_permission', { name, value: this.permissions[name] }));
        this.emit('set_connection_type', { secured: true, direct: true });
        this.delayMs = this.t.latencyMs * 2 + 4;
        this.emit('update_quality_status', { delayMs: this.delayMs });
        this.setState('connected');
        this.emit('on_connected', { resumed: msg.resumed });
        return;
      }
      case 'denied':
        if (msg.sid !== this.sid) return;
        this.clearTimers();
        this.fail('denied', 'Request declined', 'The customer clicked Deny.');
        return;
      case 'frame':
        if (this.state !== 'connected') return;
        if (msg.scene.display !== this.currentDisplay) {
          this.currentDisplay = msg.scene.display;
          this.emit('switch_display', { display: msg.scene.display });
        }
        this.lastScene = msg.scene;
        this.emit('on_rgba', msg.scene);
        return;
      case 'chat':
        this.emit('new_message', { text: msg.text });
        return;
      case 'dir': {
        const p = this.pendingDirs.get(msg.reqId);
        this.pendingDirs.delete(msg.reqId);
        p?.resolve(msg.entries);
        this.emit('update_folder_files', { isRemote: true, path: msg.path, entries: msg.entries });
        return;
      }
      case 'dir_error': {
        const p = this.pendingDirs.get(msg.reqId);
        this.pendingDirs.delete(msg.reqId);
        p?.reject(new Error(msg.err));
        return;
      }
      case 'file_get_ok': {
        const pending = this.pendingGets.get(msg.jobId);
        if (!pending) return;
        this.pendingGets.delete(msg.jobId);
        this.runTransfer(msg.jobId, msg.entry.size, () => {
          this.engine.setup.localFs.put(pending.localDir, { ...msg.entry, modified: new Date().toISOString() });
          this.emit('job_done', { id: msg.jobId, fileNum: 0 });
          this.readLocalDir(pending.localDir);
        });
        return;
      }
      case 'file_error':
        this.pendingGets.delete(msg.jobId);
        this.stopJob(msg.jobId);
        this.emit('job_error', { id: msg.jobId, err: msg.err, fileNum: 0 });
        return;
      case 'permission':
        this.permissions = { ...this.permissions, [msg.name]: msg.value };
        this.emit('set_permission', { name: msg.name, value: msg.value });
        return;
      case 'restarting':
        this.failAllJobs('The remote PC is restarting');
        this.sawOffline = false;
        this.setState('restarting');
        this.msg('restarting', 'Restarting', 'The remote PC is restarting. You will be reconnected when it is back.');
        this.armReconnectTimeout(this.t.restartMs * 10 + this.t.acceptTimeoutMs);
        return;
      case 'closed':
        this.end('peer');
        return;
      default:
        return;
    }
  }

  /* ----- internals ----- */

  private onPresenceChange(): void {
    const online = this.net.isOnline(this.peerId);
    if (this.state === 'connected' && !online) {
      this.failAllJobs('Connection lost');
      this.sawOffline = true;
      this.setState('reconnecting');
      this.msg('reconnecting', 'Connection lost', 'Trying to reconnect…');
      this.armReconnectTimeout(this.t.acceptTimeoutMs);
      return;
    }
    if ((this.state === 'restarting' || this.state === 'reconnecting') && !online) this.sawOffline = true;
    if ((this.state === 'restarting' || this.state === 'reconnecting') && online && this.sawOffline) {
      this.sawOffline = false;
      this.net.send(this.engine.id, this.peerId, { t: 'connect', sid: this.sid, from: this.engine.setup.companyName, resume: true });
    }
  }

  private needsKeyboard(): boolean {
    if (this.state !== 'connected') return false;
    if (!this.permissions.keyboard) {
      this.msg('info', 'Not allowed', 'The customer has turned off mouse and keyboard.', false);
      return false;
    }
    return true;
  }

  private runTransfer(id: number, total: number, onDone: () => void): void {
    let finished = 0;
    const step = Math.max(1, Math.round((this.t.bytesPerSec * this.t.tickMs) / 1000));
    const job: Job = {
      id,
      timer: null,
      onCancel: () => { this.stopJob(id); this.emit('job_error', { id, err: 'Cancelled', fileNum: 0 }); },
    };
    this.jobs.set(id, job);
    this.emit('job_progress', { id, fileNum: 0, speed: this.t.bytesPerSec, finishedSize: 0, totalSize: total });
    job.timer = setInterval(() => {
      finished = Math.min(total, finished + step);
      this.emit('job_progress', { id, fileNum: 0, speed: this.t.bytesPerSec, finishedSize: finished, totalSize: total });
      if (finished >= total) { this.stopJob(id); onDone(); }
    }, this.t.tickMs);
  }

  private stopJob(id: number): void {
    const job = this.jobs.get(id);
    if (job?.timer) clearInterval(job.timer);
    this.jobs.delete(id);
  }

  private failAllJobs(err: string): void {
    for (const id of [...this.jobs.keys()]) { this.stopJob(id); this.emit('job_error', { id, err, fileNum: 0 }); }
    for (const id of [...this.pendingGets.keys()]) { this.pendingGets.delete(id); this.emit('job_error', { id, err, fileNum: 0 }); }
    for (const p of this.pendingDirs.values()) p.reject(new Error(err));
    this.pendingDirs.clear();
  }

  private armAcceptTimeout(): void {
    this.later(() => {
      if (this.state === 'waiting') {
        this.net.send(this.engine.id, this.peerId, { t: 'close' });
        this.fail('no-answer', 'No answer', 'The customer did not accept in time. Try again when they are at their PC.');
      }
    }, this.t.acceptTimeoutMs);
  }

  private armReconnectTimeout(ms: number): void {
    this.later(() => {
      if (this.state === 'restarting' || this.state === 'reconnecting') {
        this.fail('offline', 'Could not reconnect', 'The device did not come back online.');
      }
    }, ms);
  }

  private fail(state: 'offline' | 'denied' | 'no-answer', title: string, text: string): void {
    this.setState(state);
    this.msg(state, title, text, state !== 'denied');
    this.cleanup();
  }

  private end(reason: 'you' | 'peer'): void {
    this.failAllJobs('Session ended');
    this.setState('closed');
    this.emit('close_success', { reason });
    this.cleanup();
  }

  private cleanup(): void {
    this.clearTimers();
    this.stopWatching?.();
    this.stopWatching = null;
    this.onEnd();
  }

  private setState(state: SessionState): void {
    this.state = state;
    this.emit('state', { state });
  }

  private msg(type: MsgboxType, title: string, text: string, retry = false): void {
    this.lastMsgbox = { type, title, text, retry };
    this.emit('msgbox', this.lastMsgbox);
  }

  private later(fn: () => void, ms = 0): void {
    const h = setTimeout(() => { this.timers.delete(h); fn(); }, ms);
    this.timers.add(h);
  }

  private clearTimers(): void {
    this.timers.forEach(clearTimeout);
    this.timers.clear();
  }
}
