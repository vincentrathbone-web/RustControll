import { expect, test, type BrowserContext, type Page } from '@playwright/test';

// The admin app and the client app open side by side in the same browser and talk over the pretend network.

const CLIENT_ID = '555123456';

async function openBoth(context: BrowserContext): Promise<{ admin: Page; client: Page }> {
  const client = await context.newPage();
  await client.goto(`/client.html?fast=1&id=${CLIENT_ID}`);
  await expect(client.getByTestId('client-id')).toHaveText('555 123 456');
  const admin = await context.newPage();
  await admin.goto('/?fast=1&reset=1');
  await expect(admin.getByRole('heading', { name: 'Devices', exact: true })).toBeVisible();
  // Add the customer's device by the ID shown in their app.
  await admin.getByRole('button', { name: 'Add device' }).click();
  await admin.getByLabel('Device ID').fill('555 123 456');
  await expect(admin.getByRole('dialog').getByRole('status')).toHaveText('Found · online now');
  await admin.getByRole('dialog').getByRole('button', { name: 'Add device' }).click();
  await expect(admin.getByTestId(`tile-${CLIENT_ID}`)).toContainText('Online');
  return { admin, client };
}

async function requestConnection(admin: Page) {
  await admin.getByTestId(`tile-${CLIENT_ID}`).getByRole('button', { name: /^New device/ }).dblclick();
  await expect(admin.getByRole('alertdialog')).toContainText('Waiting for the customer');
}

test('client home shows logo, ID, one-time code and contact details', async ({ page }) => {
  await page.goto(`/client.html?fast=1&id=${CLIENT_ID}`);
  await expect(page.getByRole('img', { name: /logo/ })).toBeVisible();
  await expect(page.getByTestId('client-id')).toHaveText('555 123 456');
  const code = await page.getByTestId('client-code').textContent();
  expect(code).toMatch(/^[a-z0-9]{6}$/);
  await page.getByRole('button', { name: 'New code' }).click();
  await expect(page.getByTestId('client-code')).not.toHaveText(code!);
  await expect(page.getByText('[YOUR PHONE]')).toBeVisible();
  await expect(page.getByText('Based on RustDesk · Made with Slint')).toBeVisible();
});

test('customer accepts with limited permissions; chat works both ways; customer disconnects', async ({ context }) => {
  const { admin, client } = await openBoth(context);
  await requestConnection(admin);

  await expect(client.getByRole('heading', { name: '[YOUR COMPANY] wants to connect' })).toBeVisible();
  await client.getByRole('switch', { name: /Copy files/ }).uncheck({ force: true });
  await client.getByRole('button', { name: 'Accept' }).click();

  await expect(client.getByText('Connected to [YOUR COMPANY]')).toBeVisible();
  await expect(client.getByRole('button', { name: 'Files' })).toHaveAttribute('aria-pressed', 'false');
  await expect(admin.getByText('Point of sale')).toBeVisible();
  await expect(admin.getByRole('tab', { name: /FRONT-DESK-PC/ })).toBeVisible();

  // Files are off, so the admin sees a warning in file transfer.
  await admin.getByRole('button', { name: 'Files' }).click();
  await expect(admin.getByText('The customer has turned off file access.')).toBeVisible();
  await admin.getByRole('button', { name: '‹ Back to session' }).click();

  // Chat both ways.
  await admin.getByRole('button', { name: /^Chat/ }).click();
  await admin.getByLabel('Message').fill('Hello from IT');
  await admin.keyboard.press('Enter');
  await expect(client.getByTestId('client-msg')).toContainText('Hello from IT');
  await client.getByLabel('Message').fill('Hi! The till printer says paper low');
  await client.getByRole('button', { name: 'Send' }).click();
  await expect(admin.locator('.ad-bubble--them')).toContainText('paper low');

  // Customer turns off mouse and keyboard mid-session.
  await client.getByRole('button', { name: 'Mouse and keyboard' }).click();
  await expect(admin.getByText('View only: the customer turned off mouse and keyboard')).toBeVisible();

  // Customer disconnects: admin gets the note dialog, client goes home.
  await client.getByRole('button', { name: 'Disconnect' }).click();
  await expect(client.getByTestId('client-id')).toBeVisible();
  await expect(admin.getByRole('dialog', { name: /ended/ })).toContainText('Session with FRONT-DESK-PC ended');
});

test('customer denies the request', async ({ context }) => {
  const { admin, client } = await openBoth(context);
  await requestConnection(admin);
  await client.getByRole('button', { name: 'Deny' }).click();
  await expect(admin.getByRole('alertdialog')).toContainText('Request declined');
  await expect(client.getByTestId('client-id')).toBeVisible();
});

test('admin disconnects and the client is told', async ({ context }) => {
  const { admin, client } = await openBoth(context);
  await requestConnection(admin);
  await client.getByRole('button', { name: 'Accept' }).click();
  await expect(admin.getByText('Direct · Encrypted')).toBeVisible();
  await admin.getByRole('button', { name: 'Disconnect' }).click();
  await expect(client.getByRole('status').filter({ hasText: 'disconnected' })).toBeVisible();
  await expect(client.getByTestId('client-id')).toBeVisible();
});

test('device info from the client app fills in on the admin side', async ({ context }) => {
  const { admin, client } = await openBoth(context);
  await expect(admin.getByTestId(`tile-${CLIENT_ID}`)).toContainText('Details fill in when you connect');
  await requestConnection(admin);
  await client.getByRole('button', { name: 'Accept' }).click();
  await expect(admin.getByText('Direct · Encrypted')).toBeVisible();
  await admin.getByRole('button', { name: 'Disconnect' }).click();
  await admin.getByRole('button', { name: 'Skip' }).click();
  await expect(admin.getByTestId(`tile-${CLIENT_ID}`)).toContainText('FRONT-DESK-PC');
  await expect(admin.getByTestId(`tile-${CLIENT_ID}`)).toContainText('Dell OptiPlex 7020');
});

test('closing the client app takes the device offline', async ({ context }) => {
  const { admin, client } = await openBoth(context);
  await client.close();
  await expect(admin.getByTestId(`tile-${CLIENT_ID}`)).toContainText('Offline');
});
