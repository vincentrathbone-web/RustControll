# RustControll

A white-label, opt-in remote support tool: your own replacement for TeamViewer and AnyDesk.

This repo holds two things:

- **`prototype/`**: the finished **TypeScript prototype**. Every screen and flow runs in a browser against a **fake engine**, so it can all be tested automatically.
- **The repo root** (work in progress): the real app, a fork of RustDesk's Rust engine with Slint screens (Windows only). RustDesk's own readme is kept as `README-RUSTDESK.md`.

All commands and paths below are for the prototype, so run them from the `prototype/` folder.

- Design canvas: https://claude.ai/artifact/6M9PUES3suSo5xZ33VEeuf
- Roadmap (targets and % complete): https://claude.ai/artifact/3xtGhfDc6Z5qmuYfVP44Uq. The source is `docs/roadmap.html`.
- Handover log between sessions and agents: [handover.md](handover.md)

## Run it

```powershell
cd prototype
npm install
npx playwright install chromium
npm run dev
```

- **Admin app (you):** http://localhost:5180/
- **Client app (your customer):** http://localhost:5180/client.html. Open it in a second tab, add its ID in the admin app, then double-click the new tile to connect.

Useful address options:

| Option | What it does |
| --- | --- |
| `?reset=1` | Admin: load the example customers, devices and history again |
| `?fast=1` | Everything happens instantly (used by tests) |
| `client.html?id=555123456` | Client: use a fixed 9-digit ID |
| `client.html?host=SHOP-PC` | Client: set the computer name |

The 9 example devices are simulated customers. The 5 online ones accept by themselves and reply once in chat.

## Test it

```powershell
npm run verify
```

This runs, in order:

1. `npm run typecheck`: TypeScript strict check.
2. `npm run test`: unit tests (Vitest) for the fake engine, saved data and CSV export.
3. `npm run e2e`: browser tests (Playwright, hidden Chromium). It starts the dev server by itself.
   - `e2e/admin.spec.ts`: every admin screen, clicked through.
   - `e2e/two-window.spec.ts`: admin and client apps side by side, talking to each other.
   - `e2e/a11y.spec.ts`: axe accessibility checks on every screen, plus keyboard-only walk-throughs.
   - `e2e/visual.spec.ts`: screenshot baselines. After a deliberate design change, update them with `npx playwright test e2e/visual.spec.ts --update-snapshots`.
   - `e2e/look.spec.ts`: saves screenshots of every screen to `test-results/look/` (run with `$env:LOOK="1"; npx playwright test e2e/look.spec.ts`).

## How it fits together

```
src/engine/   fake engine (stands in for RustDesk's Rust engine)
  types.ts      events named like RustDesk's InvokeUiSession / InvokeUiCM
  network.ts    pretend ID server + relay (BroadcastChannel between tabs)
  admin.ts      your side: AdminEngine, Session
  peer.ts       customer side: PeerEngine
  seed.ts       example devices and files
src/data/     saved on this PC only: customers, devices, session log, CSV export
src/admin/    admin app screens
src/client/   client app screens
src/shared/   theme tokens (Cupertino), shared controls, branding placeholders
```

**Moving to Rust:**

- The event names in `src/engine/types.ts` match RustDesk's UI callbacks, so each Slint screen hooks into the same events.
- `src/shared/theme.css` tokens become the Slint theme.
- `src/data/` becomes a small Rust module that stores the data in a file under `%APPDATA%`.

## Branding

Placeholders such as `[YOUR COMPANY]` live in `src/shared/brand.ts`.
