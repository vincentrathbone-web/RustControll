import { useEffect, useReducer, useRef, useState } from 'preact/hooks';
import type { PeerEngine } from '../engine/peer';
import type { Permissions } from '../engine/types';
import { BRAND } from '../shared/brand';
import { formatClock, formatTime } from '../shared/format';
import { Button, Switch, TitleBar, formatId } from '../shared/ui';

type Screen =
  | { name: 'home' }
  | { name: 'ask'; sid: string; from: string }
  | { name: 'connected'; since: number }
  | { name: 'restarting' };

interface Msg { from: 'me' | 'them'; text: string; at: number }

export function ClientApp({ peer }: { peer: PeerEngine }) {
  const [screen, setScreen] = useState<Screen>({ name: 'home' });
  const [chat, setChat] = useState<Msg[]>([]);
  const [toast, setToast] = useState<string | null>(null);
  const [, bump] = useReducer((n: number) => n + 1, 0);
  const rerender = () => bump(undefined);

  useEffect(() => {
    const show = (text: string) => { setToast(text); setTimeout(() => setToast(null), 3000); };
    const offs = [
      peer.on('add_connection', ({ sid, from }) => setScreen({ name: 'ask', sid, from })),
      peer.on('on_authorized', () => setScreen((s) => (s.name === 'connected' ? s : { name: 'connected', since: Date.now() }))),
      peer.on('remove_connection', ({ reason }) => {
        if (reason === 'restart') { setScreen({ name: 'restarting' }); return; }
        setScreen({ name: 'home' });
        setChat([]);
        if (reason === 'peer') show(`${BRAND.company} disconnected`);
      }),
      peer.on('new_message', ({ text }) => setChat((c) => [...c, { from: 'them', text, at: Date.now() }])),
      peer.on('info', ({ text }) => show(text)),
      peer.on('file_transfer_log', ({ direction, name }) => show(direction === 'in' ? `${BRAND.company} copied ${name} to this PC` : `${BRAND.company} copied ${name} from this PC`)),
    ];
    return () => offs.forEach((f) => f());
  }, [peer]);

  return (
    <div class="cl-page">
      <div class="cl-window" data-testid="client-window">
        <TitleBar title={BRAND.appName} controls="min-close" />
        {screen.name === 'home' && <Home peer={peer} onRefresh={rerender} />}
        {screen.name === 'restarting' && <Home peer={peer} onRefresh={rerender} restarting />}
        {screen.name === 'ask' && <Ask peer={peer} from={screen.from} />}
        {screen.name === 'connected' && (
          <Connected peer={peer} since={screen.since} chat={chat}
            onSend={(text) => { peer.sendChat(text); setChat((c) => [...c, { from: 'me', text, at: Date.now() }]); }} />
        )}
      </div>
      {toast && <div class="cl-toast" role="status">{toast}</div>}
    </div>
  );
}

/* ---------------- Home ---------------- */

function Home({ peer, onRefresh, restarting = false }: { peer: PeerEngine; onRefresh: () => void; restarting?: boolean }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try { await navigator.clipboard.writeText(peer.id); setCopied(true); } catch { setCopied(false); }
    setTimeout(() => setCopied(false), 2000);
  };
  return (
    <>
      <main class="cl-main">
        <div class="cl-brand">
          <div class="cl-logo" role="img" aria-label={`${BRAND.company} logo`}>[YOUR LOGO]</div>
          <span class="cl-company">{BRAND.company}</span>
        </div>
        <div class="cl-card">
          <div class="cl-row">
            <div class="cl-row__text">
              <span class="cl-label" id="your-id-label">Your ID</span>
              <span class="cl-id" aria-labelledby="your-id-label" data-testid="client-id">{formatId(peer.id)}</span>
            </div>
            <Button icon aria-label={copied ? 'Copied' : 'Copy ID'} onClick={copy}>
              {copied ? '✓' : (
                <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"><rect x="5" y="5" width="9" height="9" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M11 5V3.5A1.5 1.5 0 0 0 9.5 2h-6A1.5 1.5 0 0 0 2 3.5v6A1.5 1.5 0 0 0 3.5 11H5" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
              )}
            </Button>
          </div>
          <div class="cl-row">
            <div class="cl-row__text">
              <span class="cl-label">One-time code</span>
              <span class="cl-code" data-testid="client-code">{peer.oneTimeCode}</span>
            </div>
            <Button icon aria-label="New code" onClick={() => { peer.refreshCode(); onRefresh(); }}>
              <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6M13 2v3h-3" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
            </Button>
          </div>
        </div>
        {restarting ? (
          <div class="cl-status cl-status--wait" role="status">Restarting this PC…</div>
        ) : (
          <div class="cl-status cl-status--ok" role="status">
            <span aria-hidden="true" class="rc-dot rc-dot--online" />Ready. Read your ID to {BRAND.company} when asked.
          </div>
        )}
        <section class="cl-contact" aria-labelledby="contact-h">
          <span class="rc-eyebrow" id="contact-h">Need help? Contact us</span>
          <dl>
            <dt>Phone</dt><dd>{BRAND.phone}</dd>
            <dt>Email</dt><dd>{BRAND.email}</dd>
            <dt>Website</dt><dd>{BRAND.website}</dd>
          </dl>
        </section>
      </main>
      <footer class="cl-footer">
        <span>{BRAND.company} can only see your screen after you click Accept.</span>
        <span>Based on RustDesk · Made with Slint · v{BRAND.version}</span>
      </footer>
    </>
  );
}

/* ---------------- Accept request ---------------- */

function Ask({ peer, from }: { peer: PeerEngine; from: string }) {
  const [perms, setPerms] = useState<Permissions>({ keyboard: true, file: true, clipboard: true });
  const set = (k: keyof Permissions) => (v: boolean) => setPerms((p) => ({ ...p, [k]: v }));
  const acceptRef = useRef<HTMLButtonElement>(null);
  useEffect(() => { acceptRef.current?.focus(); }, []);
  return (
    <main class="cl-main" style={{ gap: 18, paddingTop: 28 }}>
      <div class="cl-ask">
        <div class="cl-ask__icon" aria-hidden="true">
          <svg width="32" height="32" viewBox="0 0 32 32"><rect x="3" y="5" width="26" height="17" rx="2.5" fill="none" stroke="#0066D6" stroke-width="2" /><path d="M11 27h10M16 22v5" stroke="#0066D6" stroke-width="2" stroke-linecap="round" /></svg>
        </div>
        <h1>{from} wants to connect</h1>
        <p>Your IT support is asking to see and control this PC. Only accept if you are expecting them.</p>
      </div>
      <div class="cl-card" role="group" aria-label="What they can do">
        <Switch id="perm-keyboard" label="Use mouse and keyboard" hint="Off means they can only watch" checked={perms.keyboard} onChange={set('keyboard')} />
        <Switch id="perm-file" label="Copy files to and from this PC" checked={perms.file} onChange={set('file')} />
        <Switch id="perm-clipboard" label="Share copy and paste" checked={perms.clipboard} onChange={set('clipboard')} />
      </div>
      <div class="cl-actions">
        <div class="cl-actions__row">
          <Button size="big" onClick={() => peer.deny()}>Deny</Button>
          <button ref={acceptRef} type="button" class="rc-btn rc-btn--primary rc-btn--big" onClick={() => peer.authorize(perms)}>Accept</button>
        </div>
        <span class="cl-note">You can disconnect at any time.</span>
      </div>
    </main>
  );
}

/* ---------------- Connected ---------------- */

const LABELS: Record<keyof Permissions, string> = { keyboard: 'Mouse and keyboard', file: 'Files', clipboard: 'Copy and paste' };

function Connected({ peer, since, chat, onSend }: { peer: PeerEngine; since: number; chat: Msg[]; onSend: (t: string) => void }) {
  const [, tick] = useReducer((n: number) => n + 1, 0);
  const [text, setText] = useState('');
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { const h = setInterval(() => tick(undefined), 1000); return () => clearInterval(h); }, []);
  useEffect(() => { list.current?.scrollTo({ top: list.current.scrollHeight }); }, [chat.length]);
  const perms = peer.permissions;
  return (
    <>
      <div class="cl-banner" role="status">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <span aria-hidden="true" class="rc-dot rc-dot--online" style={{ width: 10, height: 10, flexBasis: 10 }} />
          <div><b>Connected to {BRAND.company}</b><small>They can see your screen</small></div>
        </div>
        <span style={{ fontVariantNumeric: 'tabular-nums' }} aria-label="Connected for">{formatClock((Date.now() - since) / 1000)}</span>
      </div>
      <div class="cl-allowed" role="group" aria-label="Allowed">
        <span class="rc-help" style={{ marginRight: 4 }} title="Tap one to turn it off">Allowed:</span>
        {(Object.keys(LABELS) as (keyof Permissions)[]).map((k) => (
          <button key={k} type="button" class="cl-chip" aria-pressed={perms[k]} onClick={() => { peer.setPermission(k, !perms[k]); tick(undefined); }}>{LABELS[k]}</button>
        ))}
      </div>
      <section class="cl-chat" aria-label="Chat">
        <div class="cl-chat__list" ref={list} aria-live="polite">
          {chat.length === 0 && <p class="rc-help" style={{ textAlign: 'center', marginTop: 16 }}>Messages from {BRAND.company} show here.</p>}
          {chat.map((m, i) => (
            <div key={i} class={m.from === 'me' ? 'ad-bubble ad-bubble--me' : 'ad-bubble ad-bubble--them'} data-testid="client-msg">
              <span>{m.text}</span>
              <small>{m.from === 'me' ? 'You' : BRAND.company} · {formatTime(new Date(m.at))}</small>
            </div>
          ))}
        </div>
        <form onSubmit={(e) => { e.preventDefault(); if (text.trim()) { onSend(text.trim()); setText(''); } }}>
          <label for="client-chat" class="rc-visually-hidden">Message</label>
          <input id="client-chat" class="rc-input" placeholder="Type a message" value={text} onInput={(e) => setText((e.currentTarget as HTMLInputElement).value)} />
          <button type="submit" class="cl-send" aria-label="Send" disabled={!text.trim()}>
            <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"><path d="M8 13V3M3.5 7.5L8 3l4.5 4.5" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
          </button>
        </form>
      </section>
      <div class="cl-bottom">
        <Button variant="danger" size="big" block onClick={() => peer.disconnect()}>Disconnect</Button>
      </div>
    </>
  );
}
