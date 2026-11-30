/*
 * Client side engine: what runs on the customer's PC.
 * The client app's screens drive it; simulated customers use `autoAccept`.
 */
import { Emitter } from './emitter';
import { FakeFs } from './fs';
import type { Network } from './network';
import type { CmEvents, DisplayInfo, PeerInfo, Permissions, PermissionName, PlatformAdditions, RemoteScene } from './types';
import type { Wire } from './wire';

export interface PeerSetup {
  info: PeerInfo;
  additions: PlatformAdditions;
  displays: DisplayInfo[];
  files: FakeFs;
  /** Simulated customers click Accept by themselves after timing.acceptDelayMs. */
  autoAccept?: Permissions | null;
  /** Simulated customers answer the first chat message. */
  autoReply?: string | null;
  /** What is open on each monitor (fake screen content). */
  screens?: { windowTitle: string | null; windowLines: string[] }[];
}

const ALL: Permissions = { keyboard: true, file: true, clipboard: true };

export class PeerEngine extends Emitter<CmEvents> {
  readonly id: string;
  oneTimeCode: string;
  private admin: string | null = null;
  private sid: string | null = null;
  private trustedSid: string | null = null; // remembered so a restart reconnects without asking again
  private perms: Permissions = { ...ALL };
  private display = 0;
  private overlay: string | null = null;
  private replied = false;
  private unregister: (() => void) | null = null;
  private restarting = false;

  constructor(private net: Network, readonly setup: PeerSetup) {
    super();
    this.id = setup.info.id;
    this.oneTimeCode = newCode();
  }

  get connectedTo(): string | null { return this.sid ? this.admin : null; }
  get permissions(): Permissions { return { ...this.perms }; }
  get isRestarting(): boolean { return this.restarting; }

  start(): void {
    if (!this.unregister) this.unregister = this.net.register(this.id, (from, msg) => this.handle(from, msg));
  }

  stop(): void {
    this.unregister?.();
    this.unregister = null;
  }

  refreshCode(): string {
    this.oneTimeCode = newCode();
    return this.oneTimeCode;
  }

  /* ----- actions from the client screens (or a simulated customer) ----- */

  authorize(permissions: Permissions): void {
    if (!this.pendingSid || !this.admin) return;
    this.sid = this.pendingSid;
    this.pendingSid = null;
    this.trustedSid = this.sid;
    this.perms = { ...permissions };
    this.sendAccepted(false);
    this.emit('on_authorized', { sid: this.sid, permissions: this.permissions });
  }

  deny(): void {
    if (!this.pendingSid || !this.admin) return;
    this.net.send(this.id, this.admin, { t: 'denied', sid: this.pendingSid });
    this.emit('remove_connection', { sid: this.pendingSid, reason: 'you' });
    this.pendingSid = null;
  }

  setPermission(name: PermissionName, value: boolean): void {
    this.perms[name] = value;
    if (this.sid && this.admin) this.net.send(this.id, this.admin, { t: 'permission', name, value });
  }

  sendChat(text: string): void {
    if (this.sid && this.admin) this.net.send(this.id, this.admin, { t: 'chat', text });
  }

  disconnect(): void {
    if (!this.sid || !this.admin) return;
    this.net.send(this.id, this.admin, { t: 'closed' });
    const sid = this.sid;
    this.endSession();
    this.emit('remove_connection', { sid, reason: 'you' });
  }

  /* ----- messages from the admin app ----- */

  private pendingSid: string | null = null;

  private handle(from: string, msg: Wire): void {
    switch (msg.t) {
      case 'connect': {
        if (this.sid && this.admin !== from) return; // busy with someone else
        this.admin = from;
        if (msg.resume && msg.sid === this.trustedSid) {
          this.sid = msg.sid;
          this.sendAccepted(true);
          this.emit('on_authorized', { sid: msg.sid, permissions: this.permissions });
          return;
        }
        this.pendingSid = msg.sid;
        this.emit('add_connection', { sid: msg.sid, from: msg.from, requested: { ...ALL } });
        if (this.setup.autoAccept) {
          const perms = this.setup.autoAccept;
          setTimeout(() => { if (this.pendingSid === msg.sid) this.authorize(perms); }, this.net.timing.acceptDelayMs);
        }
        return;
      }
      default:
        if (from !== this.admin || !this.sid) return;
        this.handleInSession(from, msg);
    }
  }

  private handleInSession(from: string, msg: Wire): void {
    switch (msg.t) {
      case 'chat':
        this.emit('new_message', { text: msg.text });
        if (this.setup.autoReply && !this.replied) {
          this.replied = true;
          const reply = this.setup.autoReply;
          setTimeout(() => this.sendChat(reply), this.net.timing.acceptDelayMs);
        }
        return;
      case 'switch_display':
        if (msg.display >= 0 && msg.display < this.setup.displays.length) this.display = msg.display;
        this.sendFrame();
        return;
      case 'ctrl_alt_del':
        if (!this.perms.keyboard) return;
        this.overlay = 'Windows Security';
        this.emit('info', { text: 'Ctrl+Alt+Del was sent by your IT support' });
        this.sendFrame();
        setTimeout(() => { this.overlay = null; this.sendFrame(); }, 3000); // like the real Windows Security screen, it stays a few seconds
        return;
      case 'restart':
        if (!this.perms.keyboard) return;
        this.restart();
        return;
      case 'read_dir': {
        if (!this.perms.file) { this.net.send(this.id, from, { t: 'dir_error', reqId: msg.reqId, path: msg.path, err: 'File access is turned off on this PC' }); return; }
        const entries = this.setup.files.list(msg.path);
        if (!entries) this.net.send(this.id, from, { t: 'dir_error', reqId: msg.reqId, path: msg.path, err: 'Folder not found' });
        else this.net.send(this.id, from, { t: 'dir', reqId: msg.reqId, path: msg.path, entries });
        return;
      }
      case 'file_put':
        if (!this.perms.file) { this.net.send(this.id, from, { t: 'file_error', jobId: msg.jobId, err: 'File access is turned off on this PC' }); return; }
        this.setup.files.put(msg.dir, msg.entry);
        this.emit('file_transfer_log', { direction: 'in', name: msg.entry.name });
        return;
      case 'file_get': {
        if (!this.perms.file) { this.net.send(this.id, from, { t: 'file_error', jobId: msg.jobId, err: 'File access is turned off on this PC' }); return; }
        const entry = this.setup.files.find(msg.dir, msg.name);
        if (!entry || entry.isDir) this.net.send(this.id, from, { t: 'file_error', jobId: msg.jobId, err: 'File not found' });
        else {
          this.net.send(this.id, from, { t: 'file_get_ok', jobId: msg.jobId, entry });
          this.emit('file_transfer_log', { direction: 'out', name: entry.name });
        }
        return;
      }
      case 'clipboard':
        if (this.perms.clipboard) this.emit('clipboard', { content: msg.content });
        return;
      case 'close': {
        const sid = this.sid!;
        this.endSession();
        this.emit('remove_connection', { sid, reason: 'peer' });
        return;
      }
      default:
        return;
    }
  }

  private restart(): void {
    if (!this.admin || !this.sid) return;
    this.net.send(this.id, this.admin, { t: 'restarting' });
    const sid = this.sid;
    this.restarting = true;
    this.emit('remove_connection', { sid, reason: 'restart' });
    this.sid = null;
    // Give the message time to leave before the PC "turns off".
    setTimeout(() => {
      this.stop();
      setTimeout(() => {
        this.restarting = false;
        this.display = 0;
        this.start();
      }, this.net.timing.restartMs);
    }, this.net.timing.latencyMs * 3 + 5);
  }

  private endSession(): void {
    this.sid = null;
    this.trustedSid = null;
    this.pendingSid = null;
    this.overlay = null;
    this.replied = false;
  }

  private sendAccepted(resumed: boolean): void {
    if (!this.admin || !this.sid) return;
    this.net.send(this.id, this.admin, {
      t: 'accepted', sid: this.sid, permissions: this.permissions, peerInfo: this.setup.info,
      additions: this.setup.additions, displays: this.setup.displays, resumed,
    });
    this.sendFrame();
  }

  private sendFrame(): void {
    if (!this.admin || !this.sid) return;
    const screen = this.setup.screens?.[this.display] ?? { windowTitle: null, windowLines: [] };
    const scene: RemoteScene = {
      display: this.display,
      wallpaper: this.setup.additions.wallpaper,
      windowTitle: this.overlay ?? screen.windowTitle,
      windowLines: this.overlay ? ['Lock', 'Switch user', 'Sign out', 'Change a password', 'Task Manager'] : screen.windowLines,
    };
    this.net.send(this.id, this.admin, { t: 'frame', scene });
  }
}

function newCode(): string {
  const chars = 'abcdefghjkmnpqrstuvwxyz23456789';
  let s = '';
  for (let i = 0; i < 6; i++) s += chars[Math.floor(Math.random() * chars.length)];
  return s;
}
