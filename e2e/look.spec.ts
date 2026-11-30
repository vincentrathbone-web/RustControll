import { test } from '@playwright/test';

// Saves screenshots of every screen to test-results/look/ for a visual check against the design canvas.
// Run with: npx playwright test e2e/look.spec.ts
test.skip(!process.env.LOOK, 'only when LOOK=1');

test('capture admin screens', async ({ page }) => {
  const shot = (n: string) => page.screenshot({ path: `test-results/look/${n}.png` });
  await page.goto('/?fast=1&reset=1');
  await page.getByRole('heading', { name: 'Devices', exact: true }).waitFor();
  await shot('01-devices');
  await page.getByRole('button', { name: 'Details for RECEPTION-PC' }).click();
  await shot('02-details');
  await page.getByRole('button', { name: 'Connect', exact: true }).click();
  await page.getByTestId('remote-screen').waitFor();
  await page.getByRole('button', { name: /^Chat/ }).click();
  await page.getByLabel('Message').fill('Hi, looking at the printer now');
  await page.getByRole('button', { name: 'Send' }).click();
  await page.getByText(/Thanks!/).waitFor();
  await shot('03-session');
  await page.getByRole('button', { name: 'Files' }).click();
  await page.getByText('Appointments.xlsx').waitFor();
  await shot('04-files');
  await page.getByRole('button', { name: 'Disconnect' }).click();
  await page.getByRole('heading', { name: /ended/ }).waitFor();
  await shot('05-note');
  await page.getByRole('button', { name: 'Skip' }).click();
  await page.getByRole('button', { name: 'Export CSV' }).click();
  await shot('06-export');
  await page.getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: /Devices$/ }).first().click();
  await page.getByRole('button', { name: 'Add device' }).click();
  await page.getByLabel('Device ID').fill('209 447 813');
  await shot('07-add');
});
