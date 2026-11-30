import { expect, test } from '@playwright/test';

test('admin app loads', async ({ page }) => {
  await page.goto('/?fast=1&reset=1');
  await expect(page.getByRole('heading', { name: 'Devices', exact: true })).toBeVisible();
});

test('client app loads', async ({ page }) => {
  await page.goto('/client.html?fast=1');
  await expect(page.getByText('Your ID', { exact: true })).toBeVisible();
});
