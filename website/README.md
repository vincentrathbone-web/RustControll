# RustControll website

The public site for RustControll, built with [Astro](https://astro.build) as plain static files.
It is live at **https://rust.controll.co.za**, hosted by Cloudflare as static files ("Pages, now part of Workers": a Worker named `rustcontroll` with static assets only, on the Cloudflare account that also holds the `controll.co.za` zone).

Design: "bold dark tech" (concept C, picked 2 Dec 2026): night ground, purple and sun-yellow from the
shield logo, Space Grotesk headings and Inter text (self-hosted through `@fontsource`, so no Google
requests). A light version follows the visitor's system setting.

## Pages

| Page | File | What it has |
| --- | --- | --- |
| `/` | `src/pages/index.astro` | What RustControll is, the session route picture, the five steps, the screenshot guide |
| `/download/` | `src/pages/download.astro` | Download button, SmartScreen warning steps, other files (MSIX, admin app) |
| `/help/` | `src/pages/help.astro` | The customer guide (same steps as the app's "How does this work?"), screenshot guide, questions |
| `/privacy/` | `src/pages/privacy.astro` | Privacy and how it works, what the support desk keeps |
| `/404` | `src/pages/404.astro` | Page not found |
| `/help.pdf` | `public/help.pdf` | The help page printed to A4 (two pages) |

Shared parts are in `src/components/` (`Route`, `Steps`, `ScreenGuide`, `CallUs`, `Shield`) and
`src/layouts/Base.astro` (header, footer with the small admin-app link). Styles: `src/styles/global.css`.

## Latest version, always

- Download links use `…/releases/latest/download/<file>`, so they always fetch the newest release.
- The version number and sizes come from the GitHub API (`src/data.js`): read at build time, and
  refreshed in the visitor's browser by a small script in `Base.astro`. A new release shows on the
  site without a rebuild. The MSIX link (its name includes the version) is fixed up by that script too.
- If GitHub can't be reached during a build, the `fallback` in `src/data.js` is used.

## Screenshots

`public/screens/home.png` and `accept.png` are copies of `docs/screens/slint-client-home.png` and
`slint-client-accept.png`. The numbered markers are placed in `src/components/ScreenGuide.astro`
(percent positions). If the app's screens change, copy the new screenshots and check the markers.
New images need `git add -f` (the root `.gitignore` ignores `*png` and `*svg`).

## Work on it (PowerShell, from this folder)

```powershell
npm install
npm run dev        # http://localhost:4321
npm run build      # writes dist/
```

Remake the PDF after changing the help page (uses headless Edge):

```powershell
npm run build; npm run pdf; npm run build
```

## Deploy

```powershell
npx wrangler login   # once, if not signed in
npm run deploy       # astro build + wrangler deploy
```

`wrangler.jsonc` holds the settings: static assets from `dist/`, the `404` page, and the custom domain
`rust.controll.co.za` (Cloudflare made its DNS record and certificate). The workers.dev address is off.
GitHub Actions stay off: deploys are by hand from this PC.

After a new GitHub release nothing needs redeploying: the version and sizes update in the browser.
Redeploy only when the pages change (and remake the PDF if the help page changed).
