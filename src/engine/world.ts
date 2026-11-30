/* Builds the pretend world: network, simulated customers and your admin engine. */
import { AdminEngine } from './admin';
import { Network } from './network';
import { PeerEngine } from './peer';
import { ADMIN_HOME, SEED_DEVICES, adminFs, peerSetupFor } from './seed';
import { FAST_TIMING, REAL_TIMING, type Timing } from './types';

export interface World {
  net: Network;
  admin: AdminEngine;
  peers: Map<string, PeerEngine>;
  dispose(): void;
}

export function createWorld(opts: { timing?: Timing; broadcast?: boolean; companyName?: string } = {}): World {
  const timing = opts.timing ?? REAL_TIMING;
  const net = opts.broadcast ? Network.withBroadcast(timing) : new Network(timing);
  const peers = new Map<string, PeerEngine>();
  for (const dev of SEED_DEVICES) {
    const peer = new PeerEngine(net, peerSetupFor(dev));
    peers.set(dev.id, peer);
    if (dev.online) peer.start();
  }
  const admin = new AdminEngine(net, { companyName: opts.companyName ?? '[YOUR COMPANY]', localFs: adminFs(), localHome: ADMIN_HOME });
  return {
    net, admin, peers,
    dispose() { admin.dispose(); peers.forEach((p) => p.stop()); net.dispose(); },
  };
}

/** `?fast=1` in the address makes everything instant (used by browser tests). */
export function timingFromUrl(): Timing {
  try {
    return new URLSearchParams(location.search).get('fast') === '1' ? FAST_TIMING : REAL_TIMING;
  } catch {
    return REAL_TIMING;
  }
}
