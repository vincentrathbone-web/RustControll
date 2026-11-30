import { afterEach, describe, expect, it } from 'vitest';
import { AdminEngine, type Session } from '../src/engine/admin';
import { parentPath } from '../src/engine/fs';
import { Network } from '../src/engine/network';
import { PeerEngine } from '../src/engine/peer';
import { ADMIN_HOME, SEED_DEVICES, adminFs, homeDir, peerSetupFor } from '../src/engine/seed';
import type { SessionEvents } from '../src/engine/types';
import { createWorld, type World } from '../src/engine/world';
import { FakeChannelHub, fast, sleep, waitFor } from './helpers';

const RECEPTION = SEED_DEVICES[0]; // online, two monitors
const XRAY = SEED_DEVICES[2]; // offline

let world: World | null = null;
afterEach(() => { world?.dispose(); world = null; });

function record(s: Session) {
  const events: { name: keyof SessionEvents; payload: unknown }[] = [];
  s.onAny((name, payload) => events.push({ name, payload }));
  const names = () => events.map((e) => e.name);
  const last = <K extends keyof SessionEvents>(name: K) => [...events].reverse().find((e) => e.name === name)?.payload as SessionEvents[K] | undefined;
  return { events, names, last };
}

async function connected(w: World, id = RECEPTION.id) {
  const s = w.admin.connect(id);
  const rec = record(s);
  await waitFor(() => s.state === 'connected', 2000, 'connected');
  return { s, rec };
}

describe('fake engine: connecting', () => {
  it('reports an offline device straight away', () => {
    world = createWorld({ timing: fast() });
    const s = world.admin.connect(XRAY.id);
    expect(s.state).toBe('offline');
  });

  it('connects to a simulated customer who accepts, with RustDesk-style events', async () => {
    world = createWorld({ timing: fast() });
    const s = world.admin.connect(RECEPTION.id);
    const rec = record(s);
    expect(s.state).toBe('waiting');
    await waitFor(() => s.state === 'connected');
    await waitFor(() => rec.names().includes('on_rgba'));
    expect(rec.names()).toEqual(expect.arrayContaining([
      'set_peer_info', 'set_platform_additions', 'set_displays', 'set_permission', 'set_connection_type', 'on_connected', 'on_rgba',
    ]));
    expect(s.peerInfo?.hostname).toBe('RECEPTION-PC');
    expect(s.additions?.model).toBe('OptiPlex 7010');
    expect(s.displays).toHaveLength(2);
    expect(rec.last('on_rgba')?.windowTitle).toBe('Printers & scanners');
  });

  it('returns the same session when connecting twice', async () => {
    world = createWorld({ timing: fast() });
    const a = world.admin.connect(RECEPTION.id);
    expect(world.admin.connect(RECEPTION.id)).toBe(a);
  });

  it('lets a real customer accept with limited permissions', async () => {
    const net = new Network(fast());
    const peer = new PeerEngine(net, peerSetupFor(RECEPTION, { autoAccept: false }));
    peer.start();
    const admin = new AdminEngine(net, { companyName: 'Acme IT', localFs: adminFs(), localHome: ADMIN_HOME });
    const asks: string[] = [];
    peer.on('add_connection', (e) => asks.push(e.from));
    const s = admin.connect(RECEPTION.id);
    await waitFor(() => asks.length === 1);
    expect(asks[0]).toBe('Acme IT');
    expect(s.state).toBe('waiting');
    peer.authorize({ keyboard: false, file: true, clipboard: true });
    await waitFor(() => s.state === 'connected');
    expect(s.permissions.keyboard).toBe(false);
    const rec = record(s);
    expect(s.ctrlAltDel()).toBe(false);
    expect(rec.last('msgbox')?.title).toBe('Not allowed');
    admin.dispose(); peer.stop(); net.dispose();
  });

  it('handles Deny', async () => {
    const net = new Network(fast());
    const peer = new PeerEngine(net, peerSetupFor(RECEPTION, { autoAccept: false }));
    peer.start();
    const admin = new AdminEngine(net, { companyName: 'Acme IT', localFs: adminFs(), localHome: ADMIN_HOME });
    peer.on('add_connection', () => peer.deny());
    const s = admin.connect(RECEPTION.id);
    await waitFor(() => s.state === 'denied');
    admin.dispose(); peer.stop(); net.dispose();
  });

  it('gives up when nobody answers', async () => {
    const net = new Network(fast({ acceptTimeoutMs: 60 }));
    const peer = new PeerEngine(net, peerSetupFor(RECEPTION, { autoAccept: false }));
    peer.start();
    const admin = new AdminEngine(net, { companyName: 'Acme IT', localFs: adminFs(), localHome: ADMIN_HOME });
    const s = admin.connect(RECEPTION.id);
    await waitFor(() => s.state === 'no-answer');
    admin.dispose(); peer.stop(); net.dispose();
  });
});

describe('fake engine: session tools', () => {
  it('chats both ways and the simulated customer replies once', async () => {
    world = createWorld({ timing: fast() });
    const { s, rec } = await connected(world);
    const peer = world.peers.get(RECEPTION.id)!;
    const got: string[] = [];
    peer.on('new_message', (m) => got.push(m.text));
    expect(s.sendChat('Hi, looking at the printer now')).toBe(true);
    await waitFor(() => got.length === 1 && rec.names().includes('new_message'));
    expect(got[0]).toBe('Hi, looking at the printer now');
    expect(rec.last('new_message')?.text).toMatch(/Thanks/);
    s.sendChat('Second');
    await sleep(80);
    expect(rec.events.filter((e) => e.name === 'new_message')).toHaveLength(1);
  });

  it('switches monitors', async () => {
    world = createWorld({ timing: fast() });
    const { s, rec } = await connected(world);
    s.switchDisplay(1);
    await waitFor(() => s.currentDisplay === 1);
    expect(rec.last('switch_display')?.display).toBe(1);
    expect(rec.last('on_rgba')?.windowTitle).toBe('Appointments.xlsx');
  });

  it('sends Ctrl+Alt+Del', async () => {
    world = createWorld({ timing: fast() });
    const { s } = await connected(world);
    expect(s.ctrlAltDel()).toBe(true);
    await waitFor(() => s.lastScene?.windowTitle === 'Windows Security');
  });

  it('passes clipboard text when allowed', async () => {
    world = createWorld({ timing: fast() });
    const { s } = await connected(world);
    const got: string[] = [];
    world.peers.get(RECEPTION.id)!.on('clipboard', (c) => got.push(c.content));
    s.sendClipboard('\\\\server\\share');
    await waitFor(() => got.length === 1);
    expect(got[0]).toBe('\\\\server\\share');
  });
});

describe('fake engine: files', () => {
  it('lists remote folders, sends and receives files with progress', async () => {
    world = createWorld({ timing: fast() });
    const { s, rec } = await connected(world);
    const desk = homeDir(RECEPTION.username);
    const entries = await s.readRemoteDir(desk);
    expect(entries[0].isDir).toBe(true);
    expect(entries.map((e) => e.name)).toContain('Appointments.xlsx');

    const sendId = s.sendFile(ADMIN_HOME, 'Printer-driver-x64.zip', desk);
    await waitFor(() => rec.events.some((e) => e.name === 'job_done' && (e.payload as { id: number }).id === sendId));
    const progress = rec.events.filter((e) => e.name === 'job_progress' && (e.payload as { id: number }).id === sendId)
      .map((e) => (e.payload as { finishedSize: number }).finishedSize);
    expect(progress.length).toBeGreaterThan(1);
    expect(progress).toEqual([...progress].sort((a, b) => a - b));
    await waitFor(() => world!.peers.get(RECEPTION.id)!.setup.files.find(desk, 'Printer-driver-x64.zip') !== null);

    const getId = s.receiveFile(desk, 'scan-log-2026-11-28.txt', ADMIN_HOME);
    await waitFor(() => rec.events.some((e) => e.name === 'job_done' && (e.payload as { id: number }).id === getId));
    expect(world.admin.readLocalDir(ADMIN_HOME)!.map((e) => e.name)).toContain('scan-log-2026-11-28.txt');
  });

  it('can cancel a transfer', async () => {
    world = createWorld({ timing: fast({ bytesPerSec: 1_000_000, tickMs: 10 }) });
    const { s, rec } = await connected(world);
    const id = s.sendFile(ADMIN_HOME, 'Printer-driver-x64.zip', homeDir(RECEPTION.username));
    await waitFor(() => rec.names().includes('job_progress'));
    s.cancelJob(id);
    expect(rec.last('job_error')).toEqual({ id, err: 'Cancelled', fileNum: 0 });
  });

  it('blocks files when the customer turned file access off', async () => {
    world = createWorld({ timing: fast() });
    const { s, rec } = await connected(world);
    world.peers.get(RECEPTION.id)!.setPermission('file', false);
    await waitFor(() => s.permissions.file === false);
    await expect(s.readRemoteDir(homeDir(RECEPTION.username))).rejects.toThrow(/turned off/);
    const id = s.sendFile(ADMIN_HOME, 'Wi-Fi-setup.txt', homeDir(RECEPTION.username));
    await waitFor(() => rec.last('job_error')?.id === id);
  });
});

describe('fake engine: restart, drops and endings', () => {
  it('restarts the remote PC and reconnects without asking the customer again', async () => {
    world = createWorld({ timing: fast() });
    const { s, rec } = await connected(world);
    const peer = world.peers.get(RECEPTION.id)!;
    let asked = 0;
    peer.on('add_connection', () => asked++);
    expect(s.restartRemoteDevice()).toBe(true);
    await waitFor(() => s.state === 'restarting');
    await waitFor(() => !world!.net.isOnline(RECEPTION.id), 2000, 'PC off');
    await waitFor(() => s.state === 'connected', 3000, 'reconnected');
    expect(rec.last('on_connected')?.resumed).toBe(true);
    expect(asked).toBe(0);
  });

  it('reconnects after a dropped connection', async () => {
    world = createWorld({ timing: fast() });
    const { s, rec } = await connected(world);
    world.net.setCut(RECEPTION.id, true);
    expect(s.state).toBe('reconnecting');
    world.net.setCut(RECEPTION.id, false);
    await waitFor(() => s.state === 'connected');
    expect(rec.last('on_connected')?.resumed).toBe(true);
  });

  it('fails running transfers when the connection drops', async () => {
    world = createWorld({ timing: fast({ bytesPerSec: 1_000_000, tickMs: 10 }) });
    const { s, rec } = await connected(world);
    const id = s.sendFile(ADMIN_HOME, 'Printer-driver-x64.zip', homeDir(RECEPTION.username));
    await waitFor(() => rec.names().includes('job_progress'));
    world.net.setCut(RECEPTION.id, true);
    expect(rec.last('job_error')).toEqual({ id, err: 'Connection lost', fileNum: 0 });
  });

  it('ends when the customer disconnects', async () => {
    world = createWorld({ timing: fast() });
    const { s, rec } = await connected(world);
    world.peers.get(RECEPTION.id)!.disconnect();
    await waitFor(() => s.state === 'closed');
    expect(rec.last('close_success')?.reason).toBe('peer');
  });

  it('tells the customer when you disconnect', async () => {
    world = createWorld({ timing: fast() });
    const { s } = await connected(world);
    const peer = world.peers.get(RECEPTION.id)!;
    const reasons: string[] = [];
    peer.on('remove_connection', (e) => reasons.push(e.reason));
    s.close();
    expect(s.state).toBe('closed');
    await waitFor(() => reasons.length === 1);
    expect(reasons[0]).toBe('peer');
    expect(peer.connectedTo).toBeNull();
  });
});

describe('fake network across browser tabs', () => {
  it('lets an admin in one tab reach a client app in another', async () => {
    const hub = new FakeChannelHub();
    const t = fast();
    const netA = new Network(t, hub.create());
    const netB = new Network(t, hub.create());
    const peer = new PeerEngine(netB, peerSetupFor(RECEPTION, { autoAccept: false }));
    peer.on('add_connection', () => peer.authorize({ keyboard: true, file: true, clipboard: false }));
    peer.start();
    const admin = new AdminEngine(netA, { companyName: 'Acme IT', localFs: adminFs(), localHome: ADMIN_HOME });
    await waitFor(() => admin.isOnline(RECEPTION.id), 1000, 'presence');
    const s = admin.connect(RECEPTION.id);
    await waitFor(() => s.state === 'connected');
    expect(s.permissions.clipboard).toBe(false);
    peer.stop();
    await waitFor(() => !admin.isOnline(RECEPTION.id), 1000, 'gone');
    admin.dispose(); netA.dispose(); netB.dispose();
  });

  it('marks a silent tab offline after the timeout (like RustDesk REG_TIMEOUT)', async () => {
    let now = 1000;
    const hub = new FakeChannelHub();
    const t = fast({ regIntervalMs: 1_000_000 });
    const netA = new Network(t, hub.create(), () => now);
    const netB = new Network(t, hub.create(), () => now);
    netB.register('123456789', () => {});
    await sleep(10);
    expect(netA.isOnline('123456789')).toBe(true);
    now += t.regTimeoutMs + 1;
    expect(netA.isOnline('123456789')).toBe(false);
    netA.dispose(); netB.dispose();
  });
});

describe('paths', () => {
  it('finds parent folders', () => {
    expect(parentPath('C:\\Users\\reception\\Desktop')).toBe('C:\\Users\\reception');
    expect(parentPath('C:\\Users')).toBe('C:\\');
    expect(parentPath('C:\\')).toBeNull();
  });
});
