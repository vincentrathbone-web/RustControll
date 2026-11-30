import { render } from 'preact';
import '../shared/theme.css';
import './client.css';
import { FakeFs } from '../engine/fs';
import { Network } from '../engine/network';
import { PeerEngine } from '../engine/peer';
import { wallpaperFor } from '../engine/seed';
import { timingFromUrl } from '../engine/world';
import { ClientApp } from './App';

/* The client app's ID stays the same on this PC (stored), unless ?id= is given (tests). */
function deviceId(params: URLSearchParams): string {
  const fromUrl = params.get('id')?.replace(/\D/g, '');
  if (fromUrl && fromUrl.length === 9) return fromUrl;
  try {
    const saved = localStorage.getItem('rustcontroll.client.id');
    if (saved && /^\d{9}$/.test(saved)) return saved;
    const id = String(100_000_000 + Math.floor(Math.random() * 900_000_000));
    localStorage.setItem('rustcontroll.client.id', id);
    return id;
  } catch {
    return String(100_000_000 + Math.floor(Math.random() * 900_000_000));
  }
}

const params = new URLSearchParams(location.search);
const id = deviceId(params);
const net = Network.withBroadcast(timingFromUrl());
const username = 'frontdesk';
const desk = `C:\\Users\\${username}\\Desktop`;
const peer = new PeerEngine(net, {
  info: { id, hostname: params.get('host') ?? 'FRONT-DESK-PC', username, platform: 'Windows', version: '1.0.0' },
  additions: { osVersion: 'Windows 11 Pro 24H2 (build 26100)', brand: 'Dell', model: 'OptiPlex 7020', wallpaper: wallpaperFor(id) },
  displays: [{ index: 0, name: 'Monitor 1', width: 1920, height: 1080 }],
  files: new FakeFs({
    [desk]: [
      { name: 'Invoices', isDir: true, size: 0, modified: '2026-11-25T10:00:00' },
      { name: 'Price list.xlsx', isDir: false, size: 88_064, modified: '2026-11-29T14:12:00' },
      { name: 'printer-error.png', isDir: false, size: 241_664, modified: '2026-11-30T08:55:00' },
    ],
    [desk + '\\Invoices']: [{ name: 'INV-1042.pdf', isDir: false, size: 120_832, modified: '2026-11-25T10:00:00' }],
  }),
  screens: [{ windowTitle: 'Point of sale', windowLines: ['Till 1 · Ready', 'Receipt printer · Paper low'] }],
});
peer.start();

(window as unknown as { __rcClient: unknown }).__rcClient = { peer, net };

render(<ClientApp peer={peer} />, document.getElementById('app')!);
