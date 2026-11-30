/* Example data for the admin app on first start (matches the design canvas). */
import { SEED_CUSTOMERS, SEED_DEVICES, wallpaperFor } from '../engine/seed';
import type { DataShape, SessionRecord } from './store';

const local = (y: number, m: number, d: number, h: number, min: number) => new Date(y, m - 1, d, h, min).toISOString();

function rec(i: number, deviceId: string, day: number, sh: number, sm: number, minutes: number, note: string): SessionRecord {
  const start = new Date(2026, 10, day, sh, sm);
  const end = new Date(start.getTime() + minutes * 60_000);
  return { id: `seed-s${i}`, deviceId, start: start.toISOString(), end: end.toISOString(), note };
}

export function seedData(): DataShape {
  const customers = SEED_CUSTOMERS.map((name, i) => ({ id: `seed-c${i + 1}`, name }));
  const custId = (name: string) => customers.find((c) => c.name === name)!.id;
  const devices = SEED_DEVICES.map((d) => ({
    id: d.id,
    customerId: custId(d.customer),
    hostname: d.hostname,
    username: d.username,
    brand: d.brand,
    model: d.model,
    osVersion: d.osVersion,
    clientVersion: '1.0.0',
    wallpaper: wallpaperFor(d.id),
    infoUpdatedAt: local(2026, 11, 28, 9, 44),
    addedAt: local(2026, 10, 1, 9, 0),
  }));
  // Smith Dental, November 2026: 7 sessions on 3 devices, 3 h 25 min (as on the Export CSV design).
  const sessions: SessionRecord[] = [
    rec(1, '184302557', 28, 9, 2, 42, 'Front-desk printer not printing. Reinstalled driver, cleared queue, test page OK.'),
    rec(2, '184302557', 19, 14, 10, 25, 'Outlook kept asking for password. Re-added account.'),
    rec(3, '184302557', 11, 8, 40, 18, 'Installed Windows updates and restarted.'),
    rec(4, '184302557', 4, 11, 5, 22, 'New scanner set up, "Scan to folder" working.'),
    rec(5, '209447813', 24, 16, 30, 35, 'VPN not connecting from home. Updated client.'),
    rec(6, '209447813', 6, 10, 0, 28, 'Moved files to new OneDrive folder.'),
    rec(7, '402918364', 13, 13, 15, 35, 'Set up second monitor and display scaling.'),
    rec(8, '520374681', 21, 9, 30, 50, 'Label printer driver for dispatch.'),
    rec(9, '735106228', 26, 15, 0, 30, 'Excel add-in crashing. Repaired Office.'),
  ];
  return { version: 1, customers, devices, sessions };
}
