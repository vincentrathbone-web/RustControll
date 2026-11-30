import { useEffect, useState } from 'preact/hooks';
import { BRAND } from '../shared/brand';
import { TitleBar } from '../shared/ui';
import { useAdmin, useLive } from './context';
import { DeviceDetails } from './DeviceDetails';
import { DevicesScreen } from './DevicesScreen';
import { AddDeviceDialog, ExportCsvDialog, NewCustomerDialog, SessionNoteDialog } from './dialogs';
import { SessionWorkspace } from './SessionWorkspace';

export type View = { name: 'devices' } | { name: 'details'; id: string } | { name: 'sessions' };
export type DialogState =
  | null
  | { kind: 'add' }
  | { kind: 'customer' }
  | { kind: 'export'; customerId?: string }
  | { kind: 'note'; recordId: string };

export function AdminApp() {
  useLive();
  const { sessions } = useAdmin();
  const [view, setView] = useState<View>({ name: 'devices' });
  const [back, setBack] = useState<View>({ name: 'devices' });
  const [dialog, setDialog] = useState<DialogState>(null);

  useEffect(() => sessions.on('ended', ({ recordId }) => {
    if (recordId) setDialog({ kind: 'note', recordId });
  }), [sessions]);

  // Leave the session view when the last tab closes.
  useEffect(() => {
    if (view.name === 'sessions' && sessions.tabs.length === 0) setView(back);
  });

  const connect = (id: string, mode: 'remote' | 'files' = 'remote') => {
    if (view.name !== 'sessions') setBack(view);
    sessions.open(id, mode);
    setView({ name: 'sessions' });
  };

  return (
    <div class="ad-window">
      <TitleBar title={BRAND.appName} logo />
      {view.name === 'devices' && (
        <DevicesScreen
          onConnect={connect}
          onDetails={(id) => setView({ name: 'details', id })}
          onAdd={() => setDialog({ kind: 'add' })}
          onNewCustomer={() => setDialog({ kind: 'customer' })}
          onShowSessions={() => { setBack(view); setView({ name: 'sessions' }); }}
        />
      )}
      {view.name === 'details' && (
        <DeviceDetails
          id={view.id}
          onBack={() => setView({ name: 'devices' })}
          onConnect={connect}
          onExport={(customerId) => setDialog({ kind: 'export', customerId })}
          onNote={(recordId) => setDialog({ kind: 'note', recordId })}
        />
      )}
      {view.name === 'sessions' && <SessionWorkspace onBack={() => setView(back)} />}

      {dialog?.kind === 'add' && <AddDeviceDialog onClose={() => setDialog(null)} onNewCustomer={() => setDialog({ kind: 'customer' })} />}
      {dialog?.kind === 'customer' && <NewCustomerDialog onClose={() => setDialog(null)} />}
      {dialog?.kind === 'export' && <ExportCsvDialog customerId={dialog.customerId} onClose={() => setDialog(null)} />}
      {dialog?.kind === 'note' && <SessionNoteDialog recordId={dialog.recordId} onClose={() => setDialog(null)} />}
    </div>
  );
}
