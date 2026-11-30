import type { ComponentChildren, JSX } from 'preact';
import type { Wallpaper } from '../engine/types';

/* ---------- Title bar (decorative Windows 11 controls) ---------- */

type Controls = 'full' | 'min-close' | 'close';

export function TitleBar({ title, controls = 'full', logo = false }: { title: string; controls?: Controls; logo?: boolean }) {
  return (
    <div class="rc-titlebar">
      <div class="rc-titlebar__title">
        {logo && <span aria-hidden="true" class="rc-titlebar__logo" />}
        <span>{title}</span>
      </div>
      <div class="rc-titlebar__controls" aria-hidden="true">
        {controls !== 'close' && (
          <span><svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" stroke-width="1" /></svg></span>
        )}
        {controls === 'full' && (
          <span><svg width="10" height="10" viewBox="0 0 10 10"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" stroke-width="1" /></svg></span>
        )}
        <span><svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1" /></svg></span>
      </div>
    </div>
  );
}

/* ---------- Button ---------- */

type ButtonProps = JSX.HTMLAttributes<HTMLButtonElement> & {
  variant?: 'primary' | 'secondary' | 'danger' | 'plain';
  size?: 'normal' | 'small' | 'big';
  pressed?: boolean;
  block?: boolean;
  icon?: boolean;
  disabled?: boolean;
  type?: 'button' | 'submit';
};

export function Button({ variant = 'secondary', size = 'normal', pressed, block, icon, class: cls, type = 'button', ...rest }: ButtonProps) {
  const classes = ['rc-btn'];
  if (variant !== 'secondary') classes.push(`rc-btn--${variant}`);
  if (size !== 'normal') classes.push(`rc-btn--${size}`);
  if (pressed) classes.push('rc-btn--pressed');
  if (block) classes.push('rc-btn--block');
  if (icon) classes.push('rc-btn--icon');
  if (cls) classes.push(String(cls));
  return <button type={type} class={classes.join(' ')} aria-pressed={pressed === undefined ? undefined : pressed} {...rest} />;
}

/* ---------- Switch ---------- */

export function Switch({ id, label, hint, checked, onChange, disabled }: {
  id: string; label: string; hint?: string; checked: boolean; onChange: (v: boolean) => void; disabled?: boolean;
}) {
  return (
    <label class="rc-switch-row" for={id}>
      <span class="rc-switch-text">
        <b>{label}</b>
        {hint && <small>{hint}</small>}
      </span>
      <span class="rc-switch">
        <input id={id} type="checkbox" role="switch" checked={checked} disabled={disabled}
          onChange={(e) => onChange((e.currentTarget as HTMLInputElement).checked)} />
        <span class="rc-switch__track" />
        <span class="rc-switch__knob" />
      </span>
    </label>
  );
}

/* ---------- Status ---------- */

export function OnlinePill({ online }: { online: boolean }) {
  return (
    <span class={online ? 'rc-pill rc-pill--online' : 'rc-pill'}>
      <span aria-hidden="true" class={online ? 'rc-dot rc-dot--online' : 'rc-dot'} />
      {online ? 'Online' : 'Offline'}
    </span>
  );
}

/* ---------- Wallpaper thumbnail (stand-in for the customer's real wallpaper) ---------- */

export function WallpaperThumb({ wallpaper, width = 160, label, children }: {
  wallpaper: Wallpaper; width?: number | string; label?: string; children?: ComponentChildren;
}) {
  return (
    <div style={{ position: 'relative', width, aspectRatio: '16 / 9', maxWidth: '100%', borderRadius: 8, overflow: 'hidden', flex: '0 0 auto' }}>
      <svg viewBox="0 0 160 90" preserveAspectRatio="xMidYMid slice" width="100%" height="100%" role={label ? 'img' : undefined}
        aria-label={label} aria-hidden={label ? undefined : 'true'} style={{ display: 'block' }}>
        <rect width="160" height="90" fill={wallpaper.sky} />
        <circle cx="118" cy="26" r="11" fill={wallpaper.sun} />
        <polygon points="0,62 38,38 74,58 108,34 160,60 160,90 0,90" fill={wallpaper.hill} />
        <polygon points="0,74 52,62 100,72 160,64 160,90 0,90" fill={wallpaper.ground} />
      </svg>
      {children}
    </div>
  );
}

/* ---------- Dialog ---------- */

export function Dialog({ title, labelledBy, onClose, children, width = 560 }: {
  title: string; labelledBy: string; onClose: () => void; children: ComponentChildren; width?: number;
}) {
  return (
    <div class="rc-dialog-backdrop" onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}
      onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
      <div class="rc-dialog" role="dialog" aria-modal="true" aria-labelledby={labelledBy} style={{ width }}>
        <TitleBar title={title} controls="close" />
        {children}
      </div>
    </div>
  );
}

/* ---------- Helpers ---------- */

/** "184302557" -> "184 302 557" */
export function formatId(id: string): string {
  return id.replace(/\D/g, '').replace(/(\d{3})(?=\d)/g, '$1 ');
}
