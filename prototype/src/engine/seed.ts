/*
 * Example world: 3 customers, 9 devices (5 online), files on each PC.
 * Matches the example data on the design canvas. Everything here is made up.
 */
import { FakeFs } from './fs';
import type { PeerSetup } from './peer';
import type { FileEntry, Permissions, Wallpaper } from './types';

export const WALLPAPERS: Wallpaper[] = [
  { sky: '#8EC5FC', sun: '#FFE08A', hill: '#4F9D69', ground: '#2F6B45' },
  { sky: '#F6B092', sun: '#FFF1C1', hill: '#B0587A', ground: '#6B2E55' },
  { sky: '#1E2A4A', sun: '#E8E6D9', hill: '#3A4F7A', ground: '#16203A' },
  { sky: '#BDE3F2', sun: '#FFFFFF', hill: '#7FA7B8', ground: '#3F6475' },
  { sky: '#FBD786', sun: '#F7797D', hill: '#C06C84', ground: '#6C5B7B' },
  { sky: '#A8E6CF', sun: '#FFD3B6', hill: '#56A39A', ground: '#2E6E6A' },
];

export function wallpaperFor(id: string): Wallpaper {
  let h = 0;
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return WALLPAPERS[h % WALLPAPERS.length];
}

export interface SeedDevice {
  id: string;
  customer: string;
  hostname: string;
  username: string;
  brand: string;
  model: string;
  osVersion: string;
  online: boolean;
}

export const SEED_CUSTOMERS = ['Smith Dental', 'Harbor Logistics', 'Bayview Accounting'];

export const SEED_DEVICES: SeedDevice[] = [
  { id: '184302557', customer: 'Smith Dental', hostname: 'RECEPTION-PC', username: 'reception', brand: 'Dell', model: 'OptiPlex 7010', osVersion: 'Windows 11 Pro 24H2 (build 26100)', online: true },
  { id: '209447813', customer: 'Smith Dental', hostname: 'DR-SMITH-LAPTOP', username: 'jsmith', brand: 'Lenovo', model: 'ThinkPad T14 Gen 4', osVersion: 'Windows 11 Pro 24H2 (build 26100)', online: true },
  { id: '317650092', customer: 'Smith Dental', hostname: 'XRAY-WS01', username: 'xray', brand: 'HP', model: 'Z2 G9 Tower', osVersion: 'Windows 10 Pro 22H2 (build 19045)', online: false },
  { id: '402918364', customer: 'Smith Dental', hostname: 'ADMIN-PC', username: 'office', brand: 'Dell', model: 'OptiPlex 3000', osVersion: 'Windows 11 Pro 23H2 (build 22631)', online: true },
  { id: '520374681', customer: 'Harbor Logistics', hostname: 'DISPATCH-01', username: 'dispatch', brand: 'HP', model: 'EliteDesk 800 G6', osVersion: 'Windows 11 Pro 24H2 (build 26100)', online: true },
  { id: '611829045', customer: 'Harbor Logistics', hostname: 'WAREHOUSE-TAB', username: 'warehouse', brand: 'Microsoft', model: 'Surface Go 3', osVersion: 'Windows 11 Home 23H2 (build 22631)', online: false },
  { id: '735106228', customer: 'Harbor Logistics', hostname: 'MANAGER-LT', username: 'mnaidoo', brand: 'Dell', model: 'Latitude 5440', osVersion: 'Windows 11 Pro 24H2 (build 26100)', online: true },
  { id: '846203719', customer: 'Bayview Accounting', hostname: 'BOOKKEEPER-PC', username: 'books', brand: 'Lenovo', model: 'ThinkCentre M70q Gen 4', osVersion: 'Windows 11 Pro 24H2 (build 26100)', online: false },
  { id: '958340176', customer: 'Bayview Accounting', hostname: 'PARTNER-LT', username: 'partner', brand: 'Microsoft', model: 'Surface Laptop 5', osVersion: 'Windows 11 Pro 23H2 (build 22631)', online: false },
];

const d = (name: string, modified: string): FileEntry => ({ name, isDir: true, size: 0, modified });
const f = (name: string, size: number, modified: string): FileEntry => ({ name, isDir: false, size, modified });

export const ADMIN_HOME = 'C:\\Users\\You\\Downloads';

export function adminFs(): FakeFs {
  return new FakeFs({
    [ADMIN_HOME]: [
      d('Drivers', '2026-11-27T10:12:00'),
      d('Scripts', '2026-11-19T15:40:00'),
      f('Printer-driver-x64.zip', 35_861_709, '2026-11-28T08:51:00'),
      f('Network-check.ps1', 4_096, '2026-11-14T11:02:00'),
      f('Remote-support-guide.pdf', 1_153_434, '2026-11-02T09:30:00'),
      f('Wi-Fi-setup.txt', 2_048, '2026-10-30T16:18:00'),
    ],
    [ADMIN_HOME + '\\Drivers']: [f('Scanner-driver.exe', 18_874_368, '2026-11-27T10:12:00')],
    [ADMIN_HOME + '\\Scripts']: [f('Clear-print-queue.ps1', 1_536, '2026-11-19T15:40:00')],
  });
}

export function peerFs(username: string): FakeFs {
  const desk = `C:\\Users\\${username}\\Desktop`;
  return new FakeFs({
    [desk]: [
      d('Patient scans', '2026-11-28T09:15:00'),
      d('Templates', '2026-10-11T12:00:00'),
      f('scan-log-2026-11-28.txt', 18_432, '2026-11-28T09:20:00'),
      f('Appointments.xlsx', 225_280, '2026-11-27T17:05:00'),
      f('Fax cover.docx', 36_864, '2026-09-09T10:44:00'),
    ],
    [desk + '\\Patient scans']: [f('scan-0001.pdf', 512_000, '2026-11-28T09:15:00')],
    [desk + '\\Templates']: [f('Letterhead.dotx', 48_128, '2026-10-11T12:00:00')],
    [`C:\\Users\\${username}\\Documents`]: [f('Notes.txt', 1_024, '2026-11-01T08:00:00')],
  });
}

export function homeDir(username: string): string {
  return `C:\\Users\\${username}\\Desktop`;
}

const ALL: Permissions = { keyboard: true, file: true, clipboard: true };

export function peerSetupFor(dev: SeedDevice, opts: { autoAccept?: boolean } = {}): PeerSetup {
  const twoScreens = dev.hostname === 'RECEPTION-PC' || dev.hostname === 'DISPATCH-01';
  return {
    info: { id: dev.id, hostname: dev.hostname, username: dev.username, platform: 'Windows', version: '1.0.0' },
    additions: { osVersion: dev.osVersion, brand: dev.brand, model: dev.model, wallpaper: wallpaperFor(dev.id) },
    displays: twoScreens
      ? [{ index: 0, name: 'Monitor 1', width: 1920, height: 1080 }, { index: 1, name: 'Monitor 2', width: 1920, height: 1080 }]
      : [{ index: 0, name: 'Monitor 1', width: 1920, height: 1080 }],
    files: peerFs(dev.username),
    autoAccept: opts.autoAccept === false ? null : ALL,
    autoReply: 'Thanks! I can see the mouse moving.',
    screens: [
      { windowTitle: 'Printers & scanners', windowLines: ['Front desk printer · Offline', 'Microsoft Print to PDF', 'Add device'] },
      { windowTitle: 'Appointments.xlsx', windowLines: ['Mon 30 Nov · 14 bookings', 'Tue 1 Dec · 11 bookings'] },
    ],
  };
}
