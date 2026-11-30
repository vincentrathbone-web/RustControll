import { useEffect, useRef, useState } from 'preact/hooks';
import { exportFileName, exportRows, summarize, toCsv, CSV_COLUMNS } from '../data/csv';
import { DataError, cleanId, durationMinutes, formatMinutes, isValidId } from '../data/store';
import { BRAND } from '../shared/brand';
import { formatTime, fromDateInput, toDateInput } from '../shared/format';
import { Button, Dialog, formatId } from '../shared/ui';
import { useAdmin } from './context';

function useAutofocus<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  useEffect(() => { ref.current?.focus(); }, []);
  return ref;
}

/* ---------------- Add device ---------------- */

export function AddDeviceDialog({ onClose, onNewCustomer }: { onClose: () => void; onNewCustomer: () => void }) {
  const { store, engine } = useAdmin();
  const customers = store.customers();
  const [id, setId] = useState('');
  const [customerId, setCustomerId] = useState(customers[0]?.id ?? '');
  const [error, setError] = useState<string | null>(null);
  const input = useAutofocus<HTMLInputElement>();

  const valid = isValidId(id);
  const clean = cleanId(id);
  const existing = valid ? store.device(clean) : undefined;
  const status = !valid ? null : existing ? { ok: false, text: `Already in your list as ${existing.hostname ?? 'a new device'}.` }
    : engine.isOnline(clean) ? { ok: true, text: 'Found · online now' } : { ok: true, text: 'Not online right now. You can still add it.' };

  const submit = (e: Event) => {
    e.preventDefault();
    try {
      store.addDevice(id, customerId);
      onClose();
    } catch (err) {
      setError(err instanceof DataError ? err.message : 'Could not add the device.');
    }
  };

  return (
    <Dialog title="Add device" labelledBy="add-h" onClose={onClose}>
      <form class="rc-dialog__body" onSubmit={submit} noValidate>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <h1 id="add-h">Add a device</h1>
          <p class="rc-help" style={{ margin: 0, fontSize: 13, lineHeight: 1.5 }}>Ask your customer to open the {BRAND.company} app and read you the 9-digit ID. Each ID belongs to one device.</p>
        </div>
        <div class="rc-field">
          <label for="device-id">Device ID</label>
          <input id="device-id" ref={input} class="rc-input" inputMode="numeric" autoComplete="off" placeholder="123 456 789"
            style={{ fontSize: 18, letterSpacing: 1 }} value={id}
            onInput={(e) => { setId((e.currentTarget as HTMLInputElement).value); setError(null); }}
            aria-describedby="device-id-help" aria-invalid={!!error} />
          <span id="device-id-help" class={error ? 'rc-help rc-help--error' : status ? (status.ok ? 'rc-help rc-help--ok' : 'rc-help rc-help--error') : 'rc-help'} role="status">
            {error ?? status?.text ?? '9 digits. Spaces are fine.'}
          </span>
        </div>
        <div class="rc-field">
          <label for="customer">Customer</label>
          {customers.length > 0 ? (
            <select id="customer" class="rc-select" value={customerId} onChange={(e) => setCustomerId((e.currentTarget as HTMLSelectElement).value)}>
              {customers.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            </select>
          ) : <p class="rc-help" style={{ margin: 0 }}>Add a customer first.</p>}
          <Button variant="plain" onClick={onNewCustomer} style={{ alignSelf: 'flex-start', minHeight: 32, padding: 0 }}>+ New customer</Button>
          <span class="rc-help">Computer name, Windows version, brand and model fill in when you first connect.</span>
        </div>
        <div class="rc-dialog__actions">
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" variant="primary" disabled={!valid || !customerId || !!existing}>Add device</Button>
        </div>
      </form>
    </Dialog>
  );
}

/* ---------------- New customer ---------------- */

export function NewCustomerDialog({ onClose }: { onClose: () => void }) {
  const { store } = useAdmin();
  const [name, setName] = useState('');
  const [error, setError] = useState<string | null>(null);
  const input = useAutofocus<HTMLInputElement>();
  const submit = (e: Event) => {
    e.preventDefault();
    try { store.addCustomer(name); onClose(); } catch (err) { setError(err instanceof DataError ? err.message : 'Could not add the customer.'); }
  };
  return (
    <Dialog title="New customer" labelledBy="cust-h" onClose={onClose} width={480}>
      <form class="rc-dialog__body" onSubmit={submit} noValidate>
        <h1 id="cust-h">New customer</h1>
        <div class="rc-field">
          <label for="customer-name">Company name</label>
          <input id="customer-name" ref={input} class="rc-input" value={name} aria-invalid={!!error} aria-describedby="customer-name-help"
            onInput={(e) => { setName((e.currentTarget as HTMLInputElement).value); setError(null); }} />
          <span id="customer-name-help" class={error ? 'rc-help rc-help--error' : 'rc-help'} role="status">{error ?? 'Devices are grouped by customer.'}</span>
        </div>
        <div class="rc-dialog__actions">
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" variant="primary" disabled={!name.trim()}>Add customer</Button>
        </div>
      </form>
    </Dialog>
  );
}

/* ---------------- Session ended note ---------------- */

export function SessionNoteDialog({ recordId, onClose }: { recordId: string; onClose: () => void }) {
  const { store } = useAdmin();
  const rec = store.session(recordId);
  const [note, setNote] = useState(rec?.note ?? '');
  const area = useAutofocus<HTMLTextAreaElement>();
  if (!rec) return null;
  const dev = store.device(rec.deviceId);
  const cust = dev ? store.customer(dev.customerId) : undefined;
  const title = rec.end ? `Session with ${dev?.hostname ?? formatId(rec.deviceId)} ended` : `Session with ${dev?.hostname ?? formatId(rec.deviceId)}`;
  return (
    <Dialog title={rec.end ? 'Session ended' : 'Session note'} labelledBy="note-h" onClose={onClose}>
      <form class="rc-dialog__body" onSubmit={(e) => { e.preventDefault(); store.setNote(recordId, note); onClose(); }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <h1 id="note-h">{title}</h1>
          <span class="rc-help" style={{ fontSize: 13 }}>{cust?.name ?? ''} · ID {formatId(rec.deviceId)}</span>
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, minmax(0, 1fr))', gap: 10 }}>
          <Stat label="Started" value={formatTime(rec.start)} />
          <Stat label="Ended" value={rec.end ? formatTime(rec.end) : '—'} />
          <Stat label="Duration" value={formatMinutes(durationMinutes(rec))} />
        </div>
        <div class="rc-field">
          <label for="session-note">What did you do?</label>
          <textarea id="session-note" ref={area} class="rc-textarea" rows={5} value={note}
            onInput={(e) => setNote((e.currentTarget as HTMLTextAreaElement).value)} />
          <span class="rc-help">Saved to this device's history and included in CSV exports.</span>
        </div>
        <div class="rc-dialog__actions">
          <Button onClick={onClose}>Skip</Button>
          <Button type="submit" variant="primary">Save note</Button>
        </div>
      </form>
    </Dialog>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 2, padding: '10px 12px', borderRadius: 10, background: 'var(--rc-bg)' }}>
      <span class="rc-eyebrow">{label}</span>
      <span style={{ fontSize: 17, fontWeight: 600, fontVariantNumeric: 'tabular-nums' }}>{value}</span>
    </div>
  );
}

/* ---------------- Export CSV ---------------- */

export function ExportCsvDialog({ customerId, onClose }: { customerId?: string; onClose: () => void }) {
  const { store } = useAdmin();
  const customers = store.customers();
  const now = new Date();
  const [cust, setCust] = useState<string>(customerId ?? customers[0]?.id ?? 'all');
  const [from, setFrom] = useState(toDateInput(new Date(now.getFullYear(), now.getMonth(), 1)));
  const [to, setTo] = useState(toDateInput(new Date(now.getFullYear(), now.getMonth() + 1, 0)));
  const [done, setDone] = useState<string | null>(null);

  const f = fromDateInput(from);
  const t = fromDateInput(to);
  const datesOk = !!f && !!t && f <= t;
  const sum = datesOk ? summarize(store, cust, f!, t!) : null;

  const exportNow = (e: Event) => {
    e.preventDefault();
    if (!datesOk || !sum || sum.sessions === 0) return;
    const csv = toCsv(exportRows(store, cust, f!, t!));
    const name = exportFileName(cust === 'all' ? '' : store.customer(cust)?.name ?? '', f!, t!);
    const url = URL.createObjectURL(new Blob([csv], { type: 'text/csv;charset=utf-8' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = name;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    setDone(name);
  };

  return (
    <Dialog title="Export sessions" labelledBy="exp-h" onClose={onClose}>
      <form class="rc-dialog__body" onSubmit={exportNow}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <h1 id="exp-h">Export for invoicing</h1>
          <p class="rc-help" style={{ margin: 0, fontSize: 13 }}>Creates a CSV file you can open in Excel or import into your invoicing tool.</p>
        </div>
        <div class="rc-field">
          <label for="exp-customer">Customer</label>
          <select id="exp-customer" class="rc-select" value={cust} onChange={(e) => { setCust((e.currentTarget as HTMLSelectElement).value); setDone(null); }}>
            {customers.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            <option value="all">All customers</option>
          </select>
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: 12 }}>
          <div class="rc-field">
            <label for="exp-from">From</label>
            <input id="exp-from" type="date" class="rc-input" value={from} onInput={(e) => { setFrom((e.currentTarget as HTMLInputElement).value); setDone(null); }} />
          </div>
          <div class="rc-field">
            <label for="exp-to">To</label>
            <input id="exp-to" type="date" class="rc-input" value={to} onInput={(e) => { setTo((e.currentTarget as HTMLInputElement).value); setDone(null); }} />
          </div>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: '12px 14px', borderRadius: 10, background: 'var(--rc-bg)' }} role="status" data-testid="export-summary">
          {!datesOk ? <span class="rc-help rc-help--error">The "From" date must be on or before the "To" date.</span> : (
            <>
              <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap', fontWeight: 600 }}>
                <span>{sum!.sessions} {sum!.sessions === 1 ? 'session' : 'sessions'} on {sum!.devices} {sum!.devices === 1 ? 'device' : 'devices'}</span>
                <span style={{ fontVariantNumeric: 'tabular-nums' }}>{formatMinutes(sum!.minutes)}</span>
              </div>
              <span class="rc-help" style={{ lineHeight: 1.5 }}>Columns: {CSV_COLUMNS.join(', ')}</span>
            </>
          )}
          {done && <span class="rc-help rc-help--ok">Saved {done} to your Downloads folder.</span>}
        </div>
        <div class="rc-dialog__actions">
          <Button onClick={onClose}>{done ? 'Close' : 'Cancel'}</Button>
          <Button type="submit" variant="primary" disabled={!datesOk || !sum || sum.sessions === 0}>Export CSV</Button>
        </div>
      </form>
    </Dialog>
  );
}
