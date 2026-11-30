import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// Accessibility checks (axe) on every screen, plus a keyboard-only walk-through.

async function axe(page: Page, label: string) {
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  const summary = results.violations.map((v) => `${label}: ${v.id} (${v.impact}) – ${v.nodes.length}× – ${v.nodes[0]?.target.join(' ')}`);
  expect(summary, summary.join('\n')).toEqual([]);
}

test('admin screens have no accessibility problems', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await expect(page.getByRole('heading', { name: 'Devices', exact: true })).toBeVisible();
  await axe(page, 'devices');

  await page.getByRole('button', { name: 'Add device' }).click();
  await axe(page, 'add device');
  await page.keyboard.press('Escape');

  await page.getByRole('button', { name: 'Details for RECEPTION-PC' }).click();
  await axe(page, 'details');
  await page.getByRole('button', { name: 'Export CSV' }).click();
  await axe(page, 'export');
  await page.getByRole('button', { name: 'Cancel' }).click();

  await page.getByRole('button', { name: 'Connect', exact: true }).click();
  await expect(page.getByTestId('remote-screen')).toBeVisible();
  await page.getByRole('button', { name: /^Chat/ }).click();
  await axe(page, 'session');
  await page.getByRole('button', { name: 'Files' }).click();
  await expect(page.getByText('Appointments.xlsx')).toBeVisible();
  await axe(page, 'files');
  await page.getByRole('button', { name: 'Disconnect' }).click();
  await expect(page.getByRole('dialog', { name: /ended/ })).toBeVisible();
  await axe(page, 'note');
});

test('client screens have no accessibility problems', async ({ context }) => {
  const client = await context.newPage();
  await client.goto('/client.html?fast=1&id=555123456');
  await expect(client.getByTestId('client-id')).toBeVisible();
  await axe(client, 'client home');

  const admin = await context.newPage();
  await admin.goto('/?fast=1&reset=1');
  await admin.getByRole('button', { name: 'Add device' }).click();
  await admin.getByLabel('Device ID').fill('555123456');
  await admin.getByRole('dialog').getByRole('button', { name: 'Add device' }).click();
  await admin.getByTestId('tile-555123456').locator('.ad-tile__main').dblclick();
  await expect(client.getByRole('button', { name: 'Accept' })).toBeVisible();
  await axe(client, 'client accept');
  await client.getByRole('button', { name: 'Accept' }).click();
  await expect(client.getByText('Connected to [YOUR COMPANY]')).toBeVisible();
  await axe(client, 'client connected');
});

test('keyboard only: add a device, connect, chat, disconnect, save a note', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await expect(page.getByRole('heading', { name: 'Devices', exact: true })).toBeVisible();

  // Add device dialog: focus starts in the ID box, Escape closes it.
  await page.getByRole('button', { name: 'Add device' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByLabel('Device ID')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // Tab to the RECEPTION-PC tile and press Enter to connect.
  const tile = page.getByTestId('tile-184302557').locator('.ad-tile__main');
  for (let i = 0; i < 40 && !(await tile.evaluate((el) => el === document.activeElement)); i++) await page.keyboard.press('Tab');
  await expect(tile).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('remote-screen')).toBeVisible();

  // Open chat with the keyboard and send a message.
  const chatBtn = page.getByRole('button', { name: /^Chat/ });
  await chatBtn.focus();
  await page.keyboard.press('Enter');
  await page.getByLabel('Message').focus();
  await page.keyboard.type('Typed with the keyboard');
  await page.keyboard.press('Enter');
  await expect(page.locator('.ad-bubble--me')).toContainText('Typed with the keyboard');

  // Disconnect, then the note box has focus; type and save with the keyboard.
  await page.getByRole('button', { name: 'Disconnect' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByLabel('What did you do?')).toBeFocused();
  await page.keyboard.type('Keyboard-only test');
  await page.keyboard.press('Tab'); // Skip
  await page.keyboard.press('Tab'); // Save note
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('client: Accept has focus so the customer can press Enter', async ({ context }) => {
  const client = await context.newPage();
  await client.goto('/client.html?fast=1&id=555123456');
  const admin = await context.newPage();
  await admin.goto('/?fast=1&reset=1');
  await admin.getByRole('button', { name: 'Add device' }).click();
  await admin.getByLabel('Device ID').fill('555123456');
  await admin.getByRole('dialog').getByRole('button', { name: 'Add device' }).click();
  await admin.getByTestId('tile-555123456').locator('.ad-tile__main').dblclick();
  await expect(client.getByRole('button', { name: 'Accept' })).toBeFocused();
  await client.keyboard.press('Enter');
  await expect(client.getByText('Connected to [YOUR COMPANY]')).toBeVisible();
});
