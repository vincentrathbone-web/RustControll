import { durationMinutes, formatMinutes } from '../data/store';
import { formatDay, formatDayTime, formatMonth, formatTime } from '../shared/format';
import { Button, OnlinePill, WallpaperThumb, formatId } from '../shared/ui';
import { useAdmin } from './context';

export function DeviceDetails({ id, onBack, onConnect, onExport, onNote }: {
  id: string;
  onBack: () => void;
  onConnect: (id: string, mode?: 'remote' | 'files') => void;
  onExport: (customerId: string) => void;
  onNote: (recordId: string) => void;
}) {
  const { store, engine } = useAdmin();
  const d = store.device(id);
  if (!d) {
    return (
      <div class="ad-details">
        <BackButton onBack={onBack} />
        <p>This device is no longer in your list.</p>
      </div>
    );
  }
  const online = engine.isOnline(d.id);
  const customer = store.customer(d.customerId);
  const history = store.sessionsFor(d.id);
  const now = new Date();
  const thisMonth = history.filter((s) => {
    const t = new Date(s.start);
    return s.end && t.getMonth() === now.getMonth() && t.getFullYear() === now.getFullYear();
  });
  const monthMinutes = thisMonth.reduce((sum, s) => sum + durationMinutes(s), 0);
  const name = d.hostname ?? 'New device';

  return (
    <main class="ad-details">
      <BackButton onBack={onBack} />
      <div class="ad-details__head">
        {d.wallpaper && <WallpaperThumb wallpaper={d.wallpaper} width={160} label={`${name} wallpaper`} />}
        <div class="ad-details__title">
          <h1>{name} <OnlinePill online={online} /></h1>
          <span class="rc-help">ID {formatId(d.id)} · {customer?.name ?? 'No customer'}</span>
        </div>
        <div class="ad-details__actions">
          <Button onClick={() => onExport(d.customerId)}>Export CSV</Button>
          <Button onClick={() => onConnect(d.id, 'files')} disabled={!online}>Transfer files</Button>
          <Button variant="primary" onClick={() => onConnect(d.id)} disabled={!online}>Connect</Button>
        </div>
      </div>
      {!online && <p class="rc-help">This device is offline. Ask the customer to open the app, then try again.</p>}

      <div class="ad-details__cols">
        <section class="rc-panel ad-card" aria-labelledby="info-h">
          <h2 id="info-h">Device info</h2>
          {d.infoUpdatedAt ? (
            <dl class="ad-info">
              <dt>Windows</dt><dd>{d.osVersion}</dd>
              <dt>Brand</dt><dd>{d.brand}</dd>
              <dt>Model</dt><dd>{d.model}</dd>
              <dt>Computer name</dt><dd>{d.hostname}</dd>
              <dt>Signed-in user</dt><dd>{d.username}</dd>
              <dt>Client app</dt><dd>{d.clientVersion}</dd>
            </dl>
          ) : <p class="rc-help">Nothing yet. Windows version, brand and model fill in when you first connect.</p>}
          {d.infoUpdatedAt && <span class="rc-help">Updated when you last connected: {formatDayTime(d.infoUpdatedAt)}</span>}
        </section>

        <section class="rc-panel ad-card" aria-labelledby="hist-h">
          <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap', alignItems: 'baseline' }}>
            <h2 id="hist-h">Session history</h2>
            <span class="rc-help" data-testid="month-summary">
              {formatMonth(now)}: {thisMonth.length} {thisMonth.length === 1 ? 'session' : 'sessions'} · {formatMinutes(monthMinutes)}
            </span>
          </div>
          {history.length === 0 ? <p class="rc-help">No sessions yet.</p> : (
            <div class="ad-table-wrap">
              <table class="ad-table">
                <thead>
                  <tr><th scope="col">Date</th><th scope="col">Start</th><th scope="col">End</th><th scope="col">Duration</th><th scope="col">Notes</th><th scope="col"><span class="rc-visually-hidden">Actions</span></th></tr>
                </thead>
                <tbody>
                  {history.map((s) => (
                    <tr key={s.id}>
                      <td style={{ whiteSpace: 'nowrap' }}>{formatDay(s.start)}</td>
                      <td>{formatTime(s.start)}</td>
                      <td>{s.end ? formatTime(s.end) : 'Running'}</td>
                      <td style={{ whiteSpace: 'nowrap' }}>{formatMinutes(durationMinutes(s))}</td>
                      <td class="note">{s.note || <span class="rc-help">No note</span>}</td>
                      <td><Button size="small" variant="plain" onClick={() => onNote(s.id)} aria-label={`Edit note for ${formatDay(s.start)} ${formatTime(s.start)}`}>Edit</Button></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      </div>
    </main>
  );
}

function BackButton({ onBack }: { onBack: () => void }) {
  return (
    <div>
      <button type="button" class="ad-back" onClick={onBack}>
        <svg aria-hidden="true" width="8" height="12" viewBox="0 0 8 12"><path d="M7 1L2 6l5 5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
        Devices
      </button>
    </div>
  );
}
