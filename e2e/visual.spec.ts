import { expect, test, type Page } from '@playwright/test';

// Screenshot baselines: catch layout breaks. Update on purpose with:  npx playwright test e2e/visual.spec.ts --update-snapshots
// Parts that change by date or at random (clock, month summary, one-time code) are masked.

const opts = { maxDiffPixelRatio: 0.01, animations: 'disabled' as const };

async function ready(page: Page) {
  await page.evaluate(() => document.fonts.ready);
}

test('devices screen', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await expect(page.getByTestId('device-count')).toHaveText('9 devices · 5 online');
  await ready(page);
  await expect(page).toHaveScreenshot('devices.png', opts);
});

test('device details', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await page.getByRole('button', { name: 'Details for RECEPTION-PC' }).click();
  await ready(page);
  await expect(page).toHaveScreenshot('details.png', { ...opts, mask: [page.getByTestId('month-summary')] });
});

test('add device dialog', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await page.getByRole('button', { name: 'Add device' }).click();
  await page.getByLabel('Device ID').fill('209 447 813');
  await ready(page);
  await expect(page).toHaveScreenshot('add-device.png', opts);
});

test('export dialog', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await page.getByRole('button', { name: 'Details for RECEPTION-PC' }).click();
  await page.getByRole('button', { name: 'Export CSV' }).click();
  await page.getByLabel('From', { exact: true }).fill('2026-11-01');
  await page.getByLabel('To', { exact: true }).fill('2026-11-29');
  await ready(page);
  await expect(page).toHaveScreenshot('export.png', { ...opts, mask: [page.getByTestId('month-summary')] });
});

test('remote session', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await page.getByTestId('tile-184302557').locator('.ad-tile__main').dblclick();
  await expect(page.getByText('Printers & scanners')).toBeVisible();
  await ready(page);
  await expect(page).toHaveScreenshot('session.png', { ...opts, mask: [page.getByLabel('Session time')] });
});

test('client home', async ({ page }) => {
  await page.setViewportSize({ width: 560, height: 720 });
  await page.goto('/client.html?fast=1&id=555123456');
  await expect(page.getByTestId('client-id')).toBeVisible();
  await ready(page);
  await expect(page).toHaveScreenshot('client-home.png', { ...opts, mask: [page.getByTestId('client-code')] });
});
