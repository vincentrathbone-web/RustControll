import { expect, test } from '@playwright/test';

test('admin app loads', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'RustControll' })).toBeVisible();
});

test('client app loads', async ({ page }) => {
  await page.goto('/client.html');
  await expect(page.getByRole('heading', { name: 'RustControll Client' })).toBeVisible();
});
