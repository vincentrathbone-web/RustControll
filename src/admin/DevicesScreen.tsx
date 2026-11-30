import { useState } from 'preact/hooks';
import type { Device } from '../data/store';
import { BRAND } from '../shared/brand';
import { Button, OnlinePill, WallpaperThumb, formatId } from '../shared/ui';
import { useAdmin } from './context';

export function DevicesScreen({ onConnect, onDetails, onAdd, onNewCustomer, onShowSessions }: {
  onConnect: (id: string) => void;
  onDetails: (id: string) => void;
  onAdd: () => void;
  onNewCustomer: () => void;
  onShowSessions: () => void;
}) {
  const { store, engine, sessions } = useAdmin();
  const [filter, setFilter] = useState<string>('all');
  const [selected, setSelected] = useState<string | null>(null);

  const customers = store.customers();
  const all = store.devices();
  const online = all.filter((d) => engine.isOnline(d.id)).length;
  const shown = filter === 'all' ? customers : customers.filter((c) => c.id === filter);

  return (
    <>
      <div class="ad-toolbar">
        <div class="ad-toolbar__left">
          <h1>Devices</h1>
          <span class="ad-count" data-testid="device-count">{all.length} {all.length === 1 ? 'device' : 'devices'} · {online} online</span>
        </div>
        <div class="ad-toolbar__right">
          {sessions.tabs.length > 0 && (
            <Button onClick={onShowSessions}>Open sessions ({sessions.tabs.length})</Button>
          )}
          <Button variant="primary" onClick={onAdd}>Add device</Button>
        </div>
      </div>
      <div class="ad-body">
        <nav class="ad-sidebar" aria-label="Customers">
          <h2 class="rc-eyebrow">Customers</h2>
          <button type="button" class="ad-filter" aria-current={filter === 'all'} onClick={() => setFilter('all')}>
            <span>All devices</span><span>{all.length}</span>
          </button>
          {customers.map((c) => (
            <button key={c.id} type="button" class="ad-filter" aria-current={filter === c.id} onClick={() => setFilter(c.id)}>
              <span>{c.name}</span><span>{store.devices(c.id).length}</span>
            </button>
          ))}
          <Button variant="plain" onClick={onNewCustomer}>+ New customer</Button>
        </nav>
        <main class="ad-content">
          <span id="tile-hint" class="rc-visually-hidden">Double-click or press Enter to connect.</span>
          {customers.length === 0 && (
            <div class="ad-empty">
              <p>No customers yet. Add your first customer, then add their devices by ID.</p>
              <Button variant="primary" onClick={onNewCustomer}>New customer</Button>
            </div>
          )}
          {shown.map((c) => {
            const devs = store.devices(c.id);
            return (
              <section key={c.id} class="ad-group" aria-labelledby={`grp-${c.id}`}>
                <h2 id={`grp-${c.id}`}>{c.name} <small>{devs.length} {devs.length === 1 ? 'device' : 'devices'}</small></h2>
                {devs.length === 0
                  ? <p class="rc-help">No devices for this customer yet.</p>
                  : (
                    <ul class="ad-grid">
                      {devs.map((d) => (
                        <DeviceTile key={d.id} device={d} online={engine.isOnline(d.id)} selected={selected === d.id}
                          onSelect={() => setSelected(d.id)} onConnect={() => onConnect(d.id)} onDetails={() => onDetails(d.id)} />
                      ))}
                    </ul>
                  )}
              </section>
            );
          })}
        </main>
      </div>
      <div class="ad-statusbar">
        <span><span aria-hidden="true" class="rc-dot rc-dot--online" />Server: {BRAND.serverAddress} · Connected</span>
        <span>Double-click a device to connect</span>
      </div>
    </>
  );
}

function DeviceTile({ device: d, online, selected, onSelect, onConnect, onDetails }: {
  device: Device; online: boolean; selected: boolean; onSelect: () => void; onConnect: () => void; onDetails: () => void;
}) {
  const name = d.hostname ?? 'New device';
  return (
    <li class="ad-tile" data-testid={`tile-${d.id}`}>
      <button type="button" class="ad-tile__main" aria-pressed={selected} aria-describedby="tile-hint"
        onClick={onSelect} onDblClick={onConnect}
        onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); onConnect(); } }}>
        <div class={online ? 'ad-tile__thumb' : 'ad-tile__thumb is-offline'}>
          {d.wallpaper ? <WallpaperThumb wallpaper={d.wallpaper} width="100%" /> : <span class="ad-tile__nopic">Picture appears after the first connection</span>}
          <OnlinePill online={online} />
        </div>
        <span class="ad-tile__name">{name}</span>
        <span class="ad-tile__meta">
          <span>ID {formatId(d.id)}</span>
          <span>{d.brand && d.model ? `${d.brand} ${d.model}` : 'Details fill in when you connect'}</span>
        </span>
      </button>
      <Button size="small" class="ad-tile__details" onClick={onDetails} aria-label={`Details for ${name}`}>Details</Button>
    </li>
  );
}
