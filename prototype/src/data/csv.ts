/* CSV export for invoicing. Opens cleanly in Excel (UTF-8 BOM, CRLF, quoted fields). */
import { durationMinutes, type Store } from './store';

export const CSV_COLUMNS = ['Date', 'Customer', 'Device', 'ID', 'Start', 'End', 'Duration (minutes)', 'Notes'] as const;

export function csvField(value: string | number): string {
  const s = String(value);
  return /[",\r\n]/.test(s) || /^\s|\s$/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

const pad = (n: number) => String(n).padStart(2, '0');
export const isoDate = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const hhmm = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

export interface ExportSummary { sessions: number; devices: number; minutes: number }

export function exportRows(store: Store, customerId: string | 'all', from: Date, to: Date): string[][] {
  return store.sessionsBetween(customerId, from, to).map((s) => {
    const dev = store.device(s.deviceId);
    const cust = dev ? store.customer(dev.customerId) : undefined;
    const start = new Date(s.start);
    const end = new Date(s.end!);
    return [
      isoDate(start), cust?.name ?? '', dev?.hostname ?? '', s.deviceId, hhmm(start), hhmm(end),
      String(durationMinutes(s)), s.note,
    ];
  });
}

export function summarize(store: Store, customerId: string | 'all', from: Date, to: Date): ExportSummary {
  const list = store.sessionsBetween(customerId, from, to);
  return {
    sessions: list.length,
    devices: new Set(list.map((s) => s.deviceId)).size,
    minutes: list.reduce((sum, s) => sum + durationMinutes(s), 0),
  };
}

export function toCsv(rows: string[][]): string {
  const lines = [CSV_COLUMNS.map(csvField).join(','), ...rows.map((r) => r.map(csvField).join(','))];
  return '﻿' + lines.join('\r\n') + '\r\n';
}

export function exportFileName(customerName: string, from: Date, to: Date): string {
  const safe = customerName.replace(/[^A-Za-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'All-customers';
  return `sessions-${safe}-${isoDate(from)}-to-${isoDate(to)}.csv`;
}
