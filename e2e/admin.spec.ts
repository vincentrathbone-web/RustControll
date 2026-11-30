import { expect, test, type Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';

const RECEPTION = '184302557';

async function open(page: Page, query = 'fast=1&reset=1') {
  await page.goto(`/?${query}`);
  await expect(page.getByRole('heading', { name: 'Devices', exact: true })).toBeVisible();
}

async function connectReception(page: Page) {
  await page.getByTestId(`tile-${RECEPTION}`).getByRole('button', { name: /^RECEPTION-PC/ }).dblclick();
  await expect(page.getByTestId('remote-screen')).toBeVisible();
}

test.describe('Devices screen', () => {
  test('shows devices grouped by customer with online status', async ({ page }) => {
    await open(page);
    await expect(page.getByTestId('device-count')).toHaveText('9 devices · 5 online');
    await expect(page.getByRole('heading', { name: /Smith Dental/ })).toBeVisible();
    await expect(page.getByTestId('tile-317650092')).toContainText('Offline');
    await expect(page.getByTestId(`tile-${RECEPTION}`)).toContainText('Online');
    await page.getByRole('button', { name: /^Harbor Logistics/ }).click();
    await expect(page.getByRole('heading', { name: /Smith Dental/ })).toHaveCount(0);
    await expect(page.locator('.ad-tile')).toHaveCount(3);
  });

  test('single click selects, double-click connects', async ({ page }) => {
    await open(page);
    const tile = page.getByTestId(`tile-${RECEPTION}`).getByRole('button', { name: /^RECEPTION-PC/ });
    await tile.click();
    await expect(tile).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByTestId('remote-screen')).toHaveCount(0);
    await tile.dblclick();
    await expect(page.getByRole('tab', { name: /^RECEPTION-PC/ })).toBeVisible();
    await expect(page.getByTestId('remote-screen')).toBeVisible();
  });

  test('Enter on a tile connects (keyboard)', async ({ page }) => {
    await open(page);
    await page.getByTestId(`tile-${RECEPTION}`).getByRole('button', { name: /^RECEPTION-PC/ }).focus();
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('remote-screen')).toBeVisible();
  });

  test('an offline device says so and offers Try again', async ({ page }) => {
    await open(page);
    await page.getByTestId('tile-317650092').getByRole('button', { name: /^XRAY-WS01/ }).dblclick();
    await expect(page.getByRole('alertdialog')).toContainText('Device is offline');
    await expect(page.getByRole('button', { name: 'Try again' })).toBeVisible();
    await page.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Devices', exact: true })).toBeVisible();
  });
});

test.describe('Add device and customers', () => {
  test('adds a device by ID and keeps it after reload', async ({ page }) => {
    await open(page);
    await page.getByRole('button', { name: 'New customer' }).click();
    await page.getByLabel('Company name').fill('Coastal Pharmacy');
    await page.getByRole('button', { name: 'Add customer' }).click();
    await expect(page.getByRole('button', { name: /^Coastal Pharmacy/ })).toBeVisible();

    await page.getByRole('button', { name: 'Add device' }).click();
    const add = page.getByRole('dialog', { name: 'Add a device' });
    await expect(add.getByRole('button', { name: 'Add device' })).toBeDisabled();
    await add.getByLabel('Device ID').fill('12345');
    await expect(add.getByRole('button', { name: 'Add device' })).toBeDisabled();
    await add.getByLabel('Device ID').fill('184 302 557');
    await expect(add.getByRole('status')).toContainText('Already in your list as RECEPTION-PC');
    await add.getByLabel('Device ID').fill('777 888 999');
    await expect(add.getByRole('status')).toContainText('Not online right now');
    await add.getByLabel('Customer').selectOption({ label: 'Coastal Pharmacy' });
    await add.getByRole('button', { name: 'Add device' }).click();

    await expect(page.getByTestId('device-count')).toHaveText('10 devices · 5 online');
    await expect(page.getByTestId('tile-777888999')).toContainText('New device');
    await open(page, 'fast=1'); // no reset: saved data loads back
    await expect(page.getByTestId('tile-777888999')).toBeVisible();
  });

  test('refuses a duplicate customer name', async ({ page }) => {
    await open(page);
    await page.getByRole('button', { name: 'New customer' }).click();
    await page.getByLabel('Company name').fill('smith dental');
    await page.getByRole('button', { name: 'Add customer' }).click();
    await expect(page.getByRole('dialog')).toContainText('already in your list');
  });
});

test.describe('Remote session', () => {
  test('switches monitors and sends Ctrl+Alt+Del', async ({ page }) => {
    await open(page);
    await connectReception(page);
    await expect(page.getByText('Printers & scanners')).toBeVisible();
    await page.getByRole('button', { name: 'Monitor 2' }).click();
    await expect(page.getByTestId('remote-screen')).toHaveAttribute('data-display', '1');
    await expect(page.getByText('Appointments.xlsx')).toBeVisible();
    await page.getByRole('button', { name: 'Ctrl+Alt+Del' }).click();
    await expect(page.getByText('Windows Security')).toBeVisible();
  });

  test('chats with the customer', async ({ page }) => {
    await open(page);
    await connectReception(page);
    await page.getByRole('button', { name: /^Chat/ }).click();
    await page.getByLabel('Message').fill('Hi, looking at the printer now');
    await page.keyboard.press('Enter');
    await expect(page.locator('.ad-bubble--me')).toHaveText(/Hi, looking at the printer now/);
    await expect(page.locator('.ad-bubble--them')).toContainText('Thanks!');
    await expect(page.getByLabel('Message')).toHaveValue('');
  });

  test('restarts the remote PC and reconnects by itself', async ({ page }) => {
    await open(page);
    await connectReception(page);
    await page.getByRole('button', { name: 'Restart & reconnect' }).click();
    await page.getByRole('dialog', { name: 'Restart remote PC' }).getByRole('button', { name: 'Restart' }).click();
    await expect(page.getByRole('alertdialog')).toContainText('Restarting');
    await expect(page.getByRole('alertdialog')).toHaveCount(0, { timeout: 5000 });
    await expect(page.getByText('Direct · Encrypted')).toBeVisible();
  });

  test('reconnects after the connection drops', async ({ page }) => {
    await open(page);
    await connectReception(page);
    await page.evaluate((id) => (window as any).__rc.world.net.setCut(id, true), RECEPTION);
    await expect(page.getByRole('alertdialog')).toContainText('Connection lost');
    await page.evaluate((id) => (window as any).__rc.world.net.setCut(id, false), RECEPTION);
    await expect(page.getByRole('alertdialog')).toHaveCount(0);
    await expect(page.getByText('Direct · Encrypted')).toBeVisible();
  });

  test('opens two sessions in tabs', async ({ page }) => {
    await open(page);
    await connectReception(page);
    await page.getByRole('button', { name: '‹ Devices' }).click();
    await page.getByTestId('tile-209447813').getByRole('button', { name: /^DR-SMITH-LAPTOP/ }).dblclick();
    await expect(page.getByRole('tab')).toHaveCount(2);
    await page.getByRole('tab', { name: /^RECEPTION-PC/ }).click();
    await expect(page.getByRole('tab', { name: /^RECEPTION-PC/ })).toHaveAttribute('aria-selected', 'true');
  });

  test('disconnect asks for a note, which shows in history', async ({ page }) => {
    await open(page);
    await page.getByRole('button', { name: 'Details for RECEPTION-PC' }).click();
    await page.getByRole('button', { name: 'Connect', exact: true }).click();
    await expect(page.getByTestId('remote-screen')).toBeVisible();
    await page.getByRole('button', { name: 'Disconnect' }).click();
    const note = page.getByRole('dialog', { name: /ended/ });
    await expect(note).toContainText('Session with RECEPTION-PC ended');
    await note.getByLabel('What did you do?').fill('Checked printer queue, all good');
    await note.getByRole('button', { name: 'Save note' }).click();
    await expect(page.getByRole('heading', { name: /^RECEPTION-PC/ })).toBeVisible();
    await expect(page.getByRole('table')).toContainText('Checked printer queue, all good');
    await expect(page.getByTestId('month-summary')).toContainText('5 sessions');
  });
});

test.describe('File transfer', () => {
  test('sends and receives files and opens folders', async ({ page }) => {
    await open(page);
    await connectReception(page);
    await page.getByRole('button', { name: 'Files' }).click();
    const local = page.getByRole('region', { name: 'This PC' });
    const remote = page.getByRole('region', { name: 'RECEPTION-PC' });
    await expect(remote).toContainText('Appointments.xlsx');

    await local.getByRole('button', { name: /Wi-Fi-setup\.txt/ }).click();
    await local.getByRole('button', { name: 'Send →' }).click();
    await expect(page.getByTestId('transfer-Wi-Fi-setup.txt')).toContainText('Done');
    await expect(remote).toContainText('Wi-Fi-setup.txt');

    await remote.getByRole('button', { name: /scan-log-2026-11-28\.txt/ }).click();
    await remote.getByRole('button', { name: '← Receive' }).click();
    await expect(page.getByTestId('transfer-scan-log-2026-11-28.txt')).toContainText('Done');
    await expect(local).toContainText('scan-log-2026-11-28.txt');

    await remote.getByRole('button', { name: /Patient scans/ }).dblclick();
    await expect(remote).toContainText('scan-0001.pdf');
    await remote.getByRole('button', { name: /Up one folder/ }).click();
    await expect(remote).toContainText('Appointments.xlsx');
  });
});

test.describe('Export CSV', () => {
  test('downloads the CSV for a customer and month', async ({ page }) => {
    await open(page);
    await page.getByRole('button', { name: 'Details for RECEPTION-PC' }).click();
    await page.getByRole('button', { name: 'Export CSV' }).click();
    const dlg = page.getByRole('dialog', { name: 'Export for invoicing' });
    await dlg.getByLabel('From', { exact: true }).fill('2026-11-01');
    await dlg.getByLabel('To', { exact: true }).fill('2026-11-29');
    await expect(dlg.getByTestId('export-summary')).toContainText('7 sessions on 3 devices');
    await expect(dlg.getByTestId('export-summary')).toContainText('3 h 25 min');
    const [download] = await Promise.all([page.waitForEvent('download'), dlg.getByRole('button', { name: 'Export CSV' }).click()]);
    expect(download.suggestedFilename()).toBe('sessions-Smith-Dental-2026-11-01-to-2026-11-29.csv');
    const text = await readFile(await download.path(), 'utf8');
    expect(text).toContain('Date,Customer,Device,ID,Start,End,Duration (minutes),Notes');
    expect(text).toContain('RECEPTION-PC,184302557,09:02,09:44,42');
    await expect(dlg).toContainText('Saved sessions-Smith-Dental');
  });

  test('warns when the dates are the wrong way round', async ({ page }) => {
    await open(page);
    await page.getByRole('button', { name: 'Details for RECEPTION-PC' }).click();
    await page.getByRole('button', { name: 'Export CSV' }).click();
    const dlg = page.getByRole('dialog', { name: 'Export for invoicing' });
    await dlg.getByLabel('From', { exact: true }).fill('2026-11-30');
    await dlg.getByLabel('To', { exact: true }).fill('2026-11-01');
    await expect(dlg).toContainText('must be on or before');
    await expect(dlg.getByRole('button', { name: 'Export CSV' })).toBeDisabled();
  });
});
