// Facts shown on the site.
// Release details (version, file names, sizes) come from the latest GitHub release:
// read once at build time (getRelease below), and refreshed in the visitor's browser by
// the script in layouts/Base.astro, so the page shows the newest version without a rebuild.
// `fallback` is only used if GitHub can't be reached during the build.

export const repo = 'https://github.com/vincentrathbone-web/RustControll';
export const api = 'https://api.github.com/repos/vincentrathbone-web/RustControll/releases/latest';

const fallback = {
  version: '0.5.2',
  client: { name: 'RustControll.exe', size: '48 MB' },
  msix: { name: 'RustControll-0.5.2.msix', size: '22 MB' },
  admin: { name: 'RustControllAdmin-Setup.exe', size: '14 MB' },
};

export const mb = (bytes) => `${Math.round(bytes / 1048576)} MB`;

// Picks the three files out of a GitHub "latest release" API answer.
export function parseRelease(json) {
  const find = (test) => json.assets.find((a) => test(a.name));
  const pick = (a) => a && { name: a.name, size: mb(a.size) };
  return {
    version: json.tag_name.replace(/^v/, ''),
    client: pick(find((n) => n === 'RustControll.exe')),
    msix: pick(find((n) => n.endsWith('.msix'))),
    admin: pick(find((n) => n === 'RustControllAdmin-Setup.exe' || n === 'RustControllAdmin.exe')),
  };
}

let cached;
export async function getRelease() {
  if (cached) return cached;
  let r = fallback;
  try {
    const res = await fetch(api, { headers: { Accept: 'application/vnd.github+json' } });
    if (res.ok) {
      const p = parseRelease(await res.json());
      r = { ...fallback, ...Object.fromEntries(Object.entries(p).filter(([, v]) => v)) };
    }
  } catch {}
  cached = { ...r, page: `${repo}/releases/latest` };
  return cached;
}

// "latest/download/<name>" always points at the newest release's file.
export const download = (name) => `${repo}/releases/latest/download/${name}`;

export const company = {
  short: 'Controll IT Services',
  legal: 'Controll IT Services (Pty) Ltd',
  phone: '+27 68 685 2742',
  phoneHref: 'tel:+27686852742',
  email: 'vincent@controll.co.za',
  site: 'https://controll.co.za',
};
