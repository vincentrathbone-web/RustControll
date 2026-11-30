/*
 * Shapes shared by the fake engine and the screens.
 * Event names copy RustDesk's own UI callbacks (src/ui_session_interface.rs `InvokeUiSession`
 * and src/ui_cm_interface.rs `InvokeUiCM`), so the screens can later be wired to the real engine.
 */

export type DeviceId = string; // 9 digits, no spaces

export interface Wallpaper { sky: string; sun: string; hill: string; ground: string }

export interface DisplayInfo { index: number; name: string; width: number; height: number }

/** RustDesk PeerInfo (subset we use). */
export interface PeerInfo {
  id: DeviceId;
  hostname: string;
  username: string;
  platform: 'Windows';
  version: string; // client app version
}

/** Extra info our client sends (RustDesk's `set_platform_additions` JSON, extended). */
export interface PlatformAdditions {
  osVersion: string;
  brand: string;
  model: string;
  wallpaper: Wallpaper;
}

export interface Permissions { keyboard: boolean; file: boolean; clipboard: boolean }
export type PermissionName = keyof Permissions;

export interface FileEntry { name: string; isDir: boolean; size: number; modified: string }

/** Fake stand-in for a video frame (`on_rgba`): what the remote screen shows. */
export interface RemoteScene {
  display: number;
  wallpaper: Wallpaper;
  windowTitle: string | null;
  windowLines: string[];
}

export type MsgboxType =
  | 'connecting' | 'waiting' | 'denied' | 'offline' | 'no-answer'
  | 'restarting' | 'reconnecting' | 'error' | 'info';

export type SessionState =
  | 'connecting' | 'waiting' | 'connected' | 'restarting' | 'reconnecting'
  | 'denied' | 'offline' | 'no-answer' | 'closed';

/** Admin side: engine -> screen events (InvokeUiSession). */
export interface SessionEvents {
  msgbox: { type: MsgboxType; title: string; text: string; retry: boolean };
  state: { state: SessionState };
  on_connected: { resumed: boolean };
  set_peer_info: PeerInfo;
  set_platform_additions: PlatformAdditions;
  set_displays: DisplayInfo[];
  switch_display: { display: number };
  set_permission: { name: PermissionName; value: boolean };
  set_connection_type: { secured: boolean; direct: boolean };
  update_quality_status: { delayMs: number };
  on_rgba: RemoteScene;
  new_message: { text: string };
  clipboard: { content: string };
  update_folder_files: { isRemote: boolean; path: string; entries: FileEntry[] };
  job_progress: { id: number; fileNum: number; speed: number; finishedSize: number; totalSize: number };
  job_done: { id: number; fileNum: number };
  job_error: { id: number; err: string; fileNum: number };
  close_success: { reason: 'you' | 'peer' };
}

/** Client side: engine -> screen events (InvokeUiCM). */
export interface CmEvents {
  add_connection: { sid: string; from: string; requested: Permissions };
  on_authorized: { sid: string; permissions: Permissions };
  remove_connection: { sid: string; reason: 'you' | 'peer' | 'restart' };
  new_message: { text: string };
  clipboard: { content: string };
  file_transfer_log: { direction: 'in' | 'out'; name: string };
  info: { text: string };
}

export interface Timing {
  latencyMs: number;        // one-way message delay
  acceptDelayMs: number;    // simulated customers: time before they click Accept
  acceptTimeoutMs: number;  // admin gives up waiting
  restartMs: number;        // how long a restart keeps the PC offline
  bytesPerSec: number;      // file transfer speed
  tickMs: number;           // progress/report interval
  regIntervalMs: number;    // presence heartbeat (RustDesk REG_INTERVAL = 15 s)
  regTimeoutMs: number;     // offline after this (RustDesk REG_TIMEOUT = 30 s)
}

export const REAL_TIMING: Timing = {
  latencyMs: 25,
  acceptDelayMs: 1500,
  acceptTimeoutMs: 60_000,
  restartMs: 6000,
  bytesPerSec: 4_300_000,
  tickMs: 200,
  regIntervalMs: 15_000,
  regTimeoutMs: 30_000,
};

export const FAST_TIMING: Timing = {
  latencyMs: 1,
  acceptDelayMs: 20,
  acceptTimeoutMs: 15_000,
  restartMs: 150,
  bytesPerSec: 200_000_000,
  tickMs: 10,
  regIntervalMs: 200,
  regTimeoutMs: 500,
};
