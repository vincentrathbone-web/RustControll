/* Messages sent between the admin app and a client app over the pretend network. */
import type { DisplayInfo, FileEntry, PeerInfo, Permissions, PermissionName, PlatformAdditions, RemoteScene } from './types';

export type Wire =
  // admin -> client
  | { t: 'connect'; sid: string; from: string; resume: boolean }
  | { t: 'chat'; text: string }
  | { t: 'switch_display'; display: number }
  | { t: 'ctrl_alt_del' }
  | { t: 'restart' }
  | { t: 'read_dir'; reqId: number; path: string }
  | { t: 'file_put'; jobId: number; dir: string; entry: FileEntry }
  | { t: 'file_get'; jobId: number; dir: string; name: string }
  | { t: 'clipboard'; content: string }
  | { t: 'close' }
  // client -> admin
  | { t: 'accepted'; sid: string; permissions: Permissions; peerInfo: PeerInfo; additions: PlatformAdditions; displays: DisplayInfo[]; resumed: boolean }
  | { t: 'denied'; sid: string }
  | { t: 'frame'; scene: RemoteScene }
  | { t: 'dir'; reqId: number; path: string; entries: FileEntry[] }
  | { t: 'dir_error'; reqId: number; path: string; err: string }
  | { t: 'file_get_ok'; jobId: number; entry: FileEntry }
  | { t: 'file_error'; jobId: number; err: string }
  | { t: 'permission'; name: PermissionName; value: boolean }
  | { t: 'restarting' }
  | { t: 'closed' };
