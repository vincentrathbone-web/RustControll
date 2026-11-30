import { useEffect, useRef, useState } from 'preact/hooks';
import { parentPath, joinPath } from '../engine/fs';
import type { FileEntry, RemoteScene } from '../engine/types';
import { formatBytes, formatClock, formatDay, formatTime } from '../shared/format';
import { Button } from '../shared/ui';
import { useAdmin, useTick } from './context';
import type { Folder, Tab } from './sessions';

export function SessionWorkspace({ onBack }: { onBack: () => void }) {
  const { sessions, store } = useAdmin();
  const tab = sessions.active;
  return (
    <div class="ad-body" style={{ flexDirection: 'column' }}>
      <div class="ad-tabs" role="tablist" aria-label="Open sessions">
        <Button variant="plain" onClick={onBack} style={{ minHeight: 38 }}>‹ Devices</Button>
        {sessions.tabs.map((t) => {
          const name = store.device(t.peerId)?.hostname ?? t.session.peerInfo?.hostname ?? t.peerId;
          const active = t.peerId === sessions.activeId;
          return (
            <div key={t.peerId} class="ad-tab" data-active={active}>
              <button type="button" role="tab" aria-selected={active} class="ad-tab__btn" onClick={() => sessions.select(t.peerId)}>
                <span aria-hidden="true" class={t.session.state === 'connected' ? 'rc-dot rc-dot--online' : 'rc-dot'} />
                {name}
                {t.unread > 0 && !active && <span class="ad-badge" aria-label={`${t.unread} new messages`}>{t.unread}</span>}
              </button>
              <button type="button" class="ad-tab__close" aria-label={`Close ${name}`} onClick={() => sessions.close(t.peerId)}>×</button>
            </div>
          );
        })}
      </div>
      {tab && <SessionView key={tab.peerId} tab={tab} />}
    </div>
  );
}

function SessionView({ tab }: { tab: Tab }) {
  const { sessions, store } = useAdmin();
  const s = tab.session;
  const connected = s.state === 'connected';
  useTick(connected);
  const [confirmRestart, setConfirmRestart] = useState(false);
  const name = store.device(tab.peerId)?.hostname ?? s.peerInfo?.hostname ?? tab.peerId;
  const elapsed = tab.connectedAt ? (Date.now() - tab.connectedAt) / 1000 : 0;

  return (
    <>
      <div class="ad-stoolbar" role="toolbar" aria-label="Session tools">
        {tab.view === 'files' ? (
          <Button variant="plain" onClick={() => sessions.setView(tab.peerId, 'remote')}>‹ Back to session</Button>
        ) : (
          <>
            {s.displays.length > 1 && (
              <div class="ad-seg" role="group" aria-label="Monitor">
                {s.displays.map((d) => (
                  <button key={d.index} type="button" aria-pressed={s.currentDisplay === d.index} disabled={!connected}
                    onClick={() => s.switchDisplay(d.index)}>{d.name}</button>
                ))}
              </div>
            )}
            <Button size="small" disabled={!connected} onClick={() => s.ctrlAltDel()}>Ctrl+Alt+Del</Button>
            <Button size="small" pressed={tab.chatOpen} onClick={() => sessions.toggleChat(tab.peerId)}>
              Chat{tab.unread > 0 && !tab.chatOpen ? ` (${tab.unread})` : ''}
            </Button>
            <Button size="small" disabled={!connected} onClick={() => sessions.setView(tab.peerId, 'files')}>Files</Button>
            <div class="ad-relative">
              <Button size="small" disabled={!connected} onClick={() => setConfirmRestart((v) => !v)} aria-expanded={confirmRestart}>Restart &amp; reconnect</Button>
              {confirmRestart && (
                <div class="ad-popover" role="dialog" aria-label="Restart remote PC">
                  <p><b>Restart {name}?</b></p>
                  <p class="rc-help">Unsaved work on that PC will be lost. You will be reconnected when it is back.</p>
                  <div class="rc-dialog__actions">
                    <Button size="small" onClick={() => setConfirmRestart(false)}>Cancel</Button>
                    <Button size="small" variant="danger" onClick={() => { setConfirmRestart(false); s.restartRemoteDevice(); }}>Restart</Button>
                  </div>
                </div>
              )}
            </div>
          </>
        )}
        <span class="ad-stoolbar__spacer" />
        {connected && <span class="ad-quality"><span aria-hidden="true" class="rc-dot rc-dot--online" />Direct · Encrypted · {s.delayMs} ms</span>}
        {tab.connectedAt && <span class="ad-timer" aria-label="Session time">{formatClock(elapsed)}</span>}
        <Button size="small" variant="danger" onClick={() => sessions.close(tab.peerId)}>Disconnect</Button>
      </div>
      {tab.view === 'files' ? <FileTransfer tab={tab} /> : (
        <div class="ad-stage">
          <div class="ad-screen" aria-label={`Screen of ${name}`} role="img">
            {tab.scene && <RemoteScreen scene={tab.scene} />}
            {tab.msgbox && s.state !== 'connected' && <MessageBox tab={tab} />}
            {connected && !s.permissions.keyboard && <div class="rc-pill" style={{ position: 'absolute', top: 12, left: 12 }}>View only: the customer turned off mouse and keyboard</div>}
            {connected && tab.msgbox?.type === 'info' && <InfoToast tab={tab} />}
          </div>
          {tab.chatOpen && <ChatPanel tab={tab} />}
        </div>
      )}
    </>
  );
}

function RemoteScreen({ scene }: { scene: RemoteScene }) {
  const w = scene.wallpaper;
  return (
    <div class="ad-screen__frame" data-testid="remote-screen" data-display={scene.display}>
      <svg viewBox="0 0 160 90" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
        <rect width="160" height="90" fill={w.sky} />
        <circle cx="118" cy="26" r="11" fill={w.sun} />
        <polygon points="0,62 38,38 74,58 108,34 160,60 160,90 0,90" fill={w.hill} />
        <polygon points="0,74 52,62 100,72 160,64 160,90 0,90" fill={w.ground} />
      </svg>
      {scene.windowTitle && (
        <div class="ad-rwin">
          <div class="ad-rwin__bar">{scene.windowTitle}</div>
          <ul>{scene.windowLines.map((l) => <li key={l}>{l}</li>)}</ul>
        </div>
      )}
      <div class="ad-taskbar" aria-hidden="true"><span /><span /><span /><span /></div>
    </div>
  );
}

function MessageBox({ tab }: { tab: Tab }) {
  const { sessions } = useAdmin();
  const m = tab.msgbox!;
  const busy = ['connecting', 'waiting', 'restarting', 'reconnecting'].includes(m.type);
  return (
    <div class="ad-msg">
      <div class="ad-msg__card" role="alertdialog" aria-labelledby="msg-title" aria-describedby="msg-text">
        {busy && <div class="ad-spinner" aria-hidden="true" />}
        <h2 id="msg-title">{m.title}</h2>
        <p id="msg-text">{m.text}</p>
        {!busy && (
          <div class="ad-msg__actions">
            <Button onClick={() => sessions.close(tab.peerId)}>Close</Button>
            {m.retry && <Button variant="primary" onClick={() => sessions.retry(tab.peerId)}>Try again</Button>}
          </div>
        )}
        {busy && m.type === 'waiting' && <div class="ad-msg__actions"><Button onClick={() => sessions.close(tab.peerId)}>Cancel</Button></div>}
      </div>
    </div>
  );
}

function InfoToast({ tab }: { tab: Tab }) {
  return <div class="rc-pill" role="status" style={{ position: 'absolute', bottom: 16, left: '50%', transform: 'translateX(-50%)', background: '#fff' }}>{tab.msgbox?.text}</div>;
}

function ChatPanel({ tab }: { tab: Tab }) {
  const { sessions } = useAdmin();
  const [text, setText] = useState('');
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { list.current?.scrollTo({ top: list.current.scrollHeight }); }, [tab.chat.length]);
  const connected = tab.session.state === 'connected';
  return (
    <aside class="ad-chat" aria-label="Chat">
      <h2>Chat</h2>
      <div class="ad-chat__list" ref={list} aria-live="polite">
        {tab.chat.length === 0 && <p class="ad-chat__empty">Messages show on the customer's screen.</p>}
        {tab.chat.map((m, i) => (
          <div key={i} class={m.from === 'me' ? 'ad-bubble ad-bubble--me' : 'ad-bubble ad-bubble--them'}>
            <span>{m.text}</span>
            <small>{m.from === 'me' ? 'You' : 'Customer'} · {formatTime(new Date(m.at))}</small>
          </div>
        ))}
      </div>
      <form onSubmit={(e) => { e.preventDefault(); if (sessions.sendChat(tab.peerId, text)) setText(''); }}>
        <label for="admin-chat" class="rc-visually-hidden">Message</label>
        <input id="admin-chat" class="rc-input" placeholder="Type a message" value={text} disabled={!connected}
          onInput={(e) => setText((e.currentTarget as HTMLInputElement).value)} />
        <Button type="submit" variant="primary" disabled={!connected || !text.trim()}>Send</Button>
      </form>
    </aside>
  );
}

/* ---------------- File transfer ---------------- */

function FileTransfer({ tab }: { tab: Tab }) {
  const { sessions, store } = useAdmin();
  const [selLocal, setSelLocal] = useState<string | null>(null);
  const [selRemote, setSelRemote] = useState<string | null>(null);
  const name = store.device(tab.peerId)?.hostname ?? tab.peerId;
  const connected = tab.session.state === 'connected';

  const isFile = (f: Folder | null, n: string | null) => !!(f && n && f.entries.find((e) => e.name === n && !e.isDir));

  return (
    <div class="ad-files">
      <p class="rc-help" style={{ margin: 0 }}>Select a file and use the arrow buttons. Double-click a folder to open it.</p>
      {!tab.session.permissions.file && connected && <p class="rc-help rc-help--error" role="alert">The customer has turned off file access.</p>}
      <div class="ad-panes">
        <Pane title="This PC" folder={tab.local} selected={selLocal} onSelect={setSelLocal}
          onOpen={(p) => { setSelLocal(null); sessions.openLocal(tab.peerId, p); }}
          action={<Button size="small" disabled={!connected || !isFile(tab.local, selLocal) || !tab.remote} onClick={() => selLocal && sessions.sendFile(tab.peerId, selLocal)}>Send →</Button>} />
        <Pane title={name} folder={tab.remote} selected={selRemote} onSelect={setSelRemote}
          onOpen={(p) => { setSelRemote(null); sessions.openRemote(tab.peerId, p); }}
          action={<Button size="small" disabled={!connected || !isFile(tab.remote, selRemote)} onClick={() => selRemote && sessions.receiveFile(tab.peerId, selRemote)}>← Receive</Button>} />
      </div>
      <section class="rc-panel ad-transfers" aria-labelledby="tr-h">
        <h2 id="tr-h">Transfers</h2>
        {tab.transfers.length === 0 && <p class="rc-help" style={{ margin: 0 }}>Nothing copied yet.</p>}
        {tab.transfers.map((t) => {
          const pct = t.total ? Math.round((t.done / t.total) * 100) : 0;
          return (
            <div key={t.id} class="ad-transfer" data-testid={`transfer-${t.name}`}>
              <span class="ad-transfer__name">{t.name} <span class="rc-help">{t.direction === 'send' ? `→ ${name}` : `← from ${name}`}</span></span>
              {t.status === 'running' && (
                <>
                  <div class="ad-progress" role="progressbar" aria-label={t.name} aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}><span style={{ width: `${pct}%` }} /></div>
                  <span class="ad-transfer__stat">{formatBytes(t.done)} of {formatBytes(t.total)} · {formatBytes(t.speed)}/s</span>
                  <Button size="small" onClick={() => tab.session.cancelJob(t.id)}>Cancel</Button>
                </>
              )}
              {t.status === 'done' && <span class="ad-ok">Done · {formatBytes(t.total)}</span>}
              {t.status === 'error' && <span class="ad-err">Failed: {t.err}</span>}
            </div>
          );
        })}
      </section>
    </div>
  );
}

const FOLDER = 'M1.5 3.5h4.5l1.5 1.5h7v8.5h-13z';
const FILE = 'M3.5 1.5h6l3 3v10h-9z';

function Pane({ title, folder, selected, onSelect, onOpen, action }: {
  title: string; folder: Folder | null; selected: string | null;
  onSelect: (n: string) => void; onOpen: (path: string) => void; action: preact.ComponentChildren;
}) {
  const up = folder ? parentPath(folder.path) : null;
  return (
    <section class="rc-panel ad-pane" aria-label={title}>
      <div class="ad-pane__head">
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
          <h2>{title}</h2>
          <span class="ad-pane__path">{folder?.path ?? 'Loading…'}</span>
        </div>
        <div class="ad-pane__nav">
          <Button size="small" disabled={!up} onClick={() => up && onOpen(up)} aria-label={`Up one folder in ${title}`}>↑ Up</Button>
          {action}
        </div>
      </div>
      {folder?.error && <p class="ad-pane__error" role="alert">{folder.error}</p>}
      <div class="ad-pane__list">
        <table>
          <thead><tr><th scope="col">Name · Size · Modified</th></tr></thead>
          <tbody>
            {(folder?.entries ?? []).map((e: FileEntry) => (
              <tr key={e.name}>
                <td>
                  <button type="button" class="ad-row" aria-selected={selected === e.name}
                    onClick={() => onSelect(e.name)}
                    onDblClick={() => e.isDir && folder && onOpen(joinPath(folder.path, e.name))}
                    onKeyDown={(k) => { if (k.key === 'Enter' && e.isDir && folder) onOpen(joinPath(folder.path, e.name)); }}>
                    <span class="ad-row__name">
                      <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"><path d={e.isDir ? FOLDER : FILE} fill="none" stroke={e.isDir ? '#0066D6' : '#6E6E73'} stroke-width="1.3" stroke-linejoin="round" /></svg>
                      {e.name}
                    </span>
                    <span class="ad-row__size">{e.isDir ? 'Folder' : formatBytes(e.size)}</span>
                    <span class="ad-row__date">{formatDay(e.modified)}</span>
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
