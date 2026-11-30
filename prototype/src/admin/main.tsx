import { render } from 'preact';
import '../shared/theme.css';
import './admin.css';
import { seedData } from '../data/seedStore';
import { Store, type StorageLike } from '../data/store';
import { createWorld, timingFromUrl } from '../engine/world';
import { BRAND } from '../shared/brand';
import { AdminApp } from './App';
import { Ctx } from './context';
import { SessionManager } from './sessions';

function safeStorage(): StorageLike | null {
  try {
    localStorage.setItem('rustcontroll.probe', '1');
    return localStorage;
  } catch {
    return null;
  }
}

const params = new URLSearchParams(location.search);
const world = createWorld({ timing: timingFromUrl(), broadcast: true, companyName: BRAND.company });
const store = new Store(safeStorage());
if (params.has('reset') || store.isEmpty) store.replaceAll(seedData());
const sessions = new SessionManager(world.admin, store);

// Handle for browser tests and debugging (e.g. window.__rc.world.net.setCut(id, true)).
(window as unknown as { __rc: unknown }).__rc = { world, store, sessions };

render(
  <Ctx.Provider value={{ world, engine: world.admin, store, sessions }}>
    <AdminApp />
  </Ctx.Provider>,
  document.getElementById('app')!,
);
