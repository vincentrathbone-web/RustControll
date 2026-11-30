import { describe, expect, it } from 'vitest';
import { csvField, exportFileName, exportRows, summarize, toCsv } from '../src/data/csv';
import { seedData } from '../src/data/seedStore';
import { DataError, MemoryStorage, Store, durationMinutes, formatMinutes, isValidId } from '../src/data/store';
import { peerSetupFor, SEED_DEVICES } from '../src/engine/seed';

function freshStore() {
  const storage = new MemoryStorage();
  return { storage, store: new Store(storage) };
}

describe('customers and devices', () => {
  it('adds customers and refuses blanks and duplicates', () => {
    const { store } = freshStore();
    const c = store.addCustomer('  Smith   Dental ');
    expect(c.name).toBe('Smith Dental');
    expect(() => store.addCustomer('smith dental')).toThrow(DataError);
    expect(() => store.addCustomer('   ')).toThrow(/Type a customer name/);
  });

  it('adds devices by 9-digit ID, with spaces allowed', () => {
    const { store } = freshStore();
    const c = store.addCustomer('Smith Dental');
    const d = store.addDevice('184 302 557', c.id);
    expect(d.id).toBe('184302557');
    expect(d.hostname).toBeNull();
    expect(() => store.addDevice('184302557', c.id)).toThrow(/already in your list/);
    expect(() => store.addDevice('12345', c.id)).toThrow(/9 digits/);
    expect(() => store.addDevice('999888777', 'nope')).toThrow(/Pick a customer/);
    expect(isValidId('184-302-557')).toBe(true);
    expect(isValidId('18430255a')).toBe(false);
  });

  it('fills in device info on connect', () => {
    const { store } = freshStore();
    const c = store.addCustomer('Smith Dental');
    store.addDevice('184302557', c.id);
    const setup = peerSetupFor(SEED_DEVICES[0]);
    store.updateDeviceInfo('184302557', setup.info, setup.additions, new Date(2026, 10, 30, 10, 0));
    const d = store.device('184302557')!;
    expect(d.hostname).toBe('RECEPTION-PC');
    expect(d.model).toBe('OptiPlex 7010');
    expect(d.wallpaper).not.toBeNull();
    expect(d.infoUpdatedAt).toBe(new Date(2026, 10, 30, 10, 0).toISOString());
  });

  it('saves to storage and loads it back', () => {
    const { storage, store } = freshStore();
    const c = store.addCustomer('Harbor Logistics');
    store.addDevice('520374681', c.id);
    const again = new Store(storage);
    expect(again.customers().map((x) => x.name)).toEqual(['Harbor Logistics']);
    expect(again.device('520374681')?.customerId).toBe(c.id);
  });

  it('survives broken saved data', () => {
    const storage = new MemoryStorage();
    storage.setItem('rustcontroll.data.v1', '{not json');
    const store = new Store(storage);
    expect(store.isEmpty).toBe(true);
  });

  it('tells listeners about changes', () => {
    const { store } = freshStore();
    let n = 0;
    store.on('changed', () => n++);
    store.addCustomer('A');
    expect(n).toBe(1);
  });
});

describe('session log', () => {
  it('records start, end and note, newest first', () => {
    const { store } = freshStore();
    const c = store.addCustomer('Smith Dental');
    store.addDevice('184302557', c.id);
    const a = store.startSession('184302557', new Date(2026, 10, 1, 9, 0));
    store.endSession(a.id, new Date(2026, 10, 1, 9, 30));
    const b = store.startSession('184302557', new Date(2026, 10, 2, 9, 0));
    store.setNote(b.id, '  Fixed printer  ');
    expect(store.sessionsFor('184302557').map((s) => s.id)).toEqual([b.id, a.id]);
    expect(store.session(b.id)?.note).toBe('Fixed printer');
    expect(store.session(b.id)?.end).toBeNull();
  });

  it('rounds duration up to whole minutes and handles sessions past midnight', () => {
    const base = { id: 'x', deviceId: '1', note: '' };
    expect(durationMinutes({ ...base, start: new Date(2026, 10, 1, 9, 0, 0).toISOString(), end: new Date(2026, 10, 1, 9, 41, 10).toISOString() })).toBe(42);
    expect(durationMinutes({ ...base, start: new Date(2026, 10, 1, 23, 50).toISOString(), end: new Date(2026, 10, 2, 0, 20).toISOString() })).toBe(30);
    expect(durationMinutes({ ...base, start: new Date(2026, 10, 1, 9, 0).toISOString(), end: null }, new Date(2026, 10, 1, 9, 5))).toBe(5);
    expect(formatMinutes(42)).toBe('42 min');
    expect(formatMinutes(107)).toBe('1 h 47 min');
    expect(formatMinutes(120)).toBe('2 h');
  });
});

describe('CSV export', () => {
  const store = new Store(new MemoryStorage());
  store.replaceAll(seedData());
  const smith = store.customers().find((c) => c.name === 'Smith Dental')!;
  const from = new Date(2026, 10, 1);
  const to = new Date(2026, 10, 30);

  it('matches the design: 7 sessions on 3 devices, 3 h 25 min', () => {
    const s = summarize(store, smith.id, from, to);
    expect(s).toEqual({ sessions: 7, devices: 3, minutes: 205 });
    expect(formatMinutes(s.minutes)).toBe('3 h 25 min');
  });

  it('includes whole start and end days and leaves out running sessions', () => {
    const s = store.startSession('184302557', new Date(2026, 10, 30, 23, 0));
    expect(summarize(store, smith.id, from, to).sessions).toBe(7);
    store.endSession(s.id, new Date(2026, 11, 1, 0, 15));
    expect(summarize(store, smith.id, from, to).sessions).toBe(8);
    expect(summarize(store, smith.id, from, new Date(2026, 10, 29)).sessions).toBe(7);
    expect(summarize(store, 'all', from, to).sessions).toBe(10);
  });

  it('writes Excel-friendly CSV with tricky notes quoted', () => {
    expect(csvField('plain')).toBe('plain');
    expect(csvField('a, b')).toBe('"a, b"');
    expect(csvField('said "hi"')).toBe('"said ""hi"""');
    expect(csvField('two\nlines')).toBe('"two\nlines"');
    const rows = exportRows(store, smith.id, from, new Date(2026, 10, 29));
    const csv = toCsv(rows);
    expect(csv.startsWith('﻿Date,Customer,Device,ID,Start,End,Duration (minutes),Notes\r\n')).toBe(true);
    expect(csv).toContain('2026-11-28,Smith Dental,RECEPTION-PC,184302557,09:02,09:44,42,"Front-desk printer not printing. Reinstalled driver, cleared queue, test page OK."');
    expect(csv).toContain('"New scanner set up, ""Scan to folder"" working."');
    expect(csv.trimEnd().split('\r\n')).toHaveLength(8);
  });

  it('names the file after the customer and dates', () => {
    expect(exportFileName('Smith Dental', from, to)).toBe('sessions-Smith-Dental-2026-11-01-to-2026-11-30.csv');
    expect(exportFileName('', from, to)).toBe('sessions-All-customers-2026-11-01-to-2026-11-30.csv');
  });
});
