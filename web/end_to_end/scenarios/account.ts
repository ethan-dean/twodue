import operationIds from '../../src/services/operations.json' with { type: 'json' };
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import type { Page } from 'playwright-core';
import { edit, emailedLink, request, WEB_URL, type Scenario } from '../harness.ts';

const FIRST_PASSWORD = 'Passw0rd!';
const SECOND_PASSWORD = 'Newpass1!';

const signIn = async (page: Page, email: string, password: string): Promise<void> => {
  await page.goto(`${WEB_URL}/login`);
  await page.fill('#email', email);
  await page.fill('#password', password);
  await page.click('button[type=submit]');
};

const register = async (page: Page, email: string): Promise<void> => {
  await page.goto(`${WEB_URL}/register`);
  await page.fill('#email', email);
  await page.fill('#password', FIRST_PASSWORD);
  await page.fill('#confirmPassword', 'Different1!');
  await page.click('button[type=submit]');
  await page.getByText('Passwords do not match').waitFor();
  await page.fill('#confirmPassword', FIRST_PASSWORD);
  await page.click('button[type=submit]');
  await page.getByText('Registration successful').waitFor();
};

const resetPassword = async (page: Page, email: string): Promise<void> => {
  await page.goto(`${WEB_URL}/forgot-password`);
  await page.fill('#email', email);
  await page.click('button[type=submit]');
  await page.getByText('If an account exists').waitFor();
  await page.goto(await emailedLink(email, 'reset-password'));
  await page.fill('#password', SECOND_PASSWORD);
  await page.fill('#confirmPassword', SECOND_PASSWORD);
  await page.click('button[type=submit]');
  await page.getByText('reset successfully').waitFor();
};

const landing: Scenario = {
  name: 'account landing page',
  run: async world => {
    const page = await world.page();
    await page.goto(WEB_URL, { waitUntil: 'networkidle' });
    await page.locator('.landing-icon').waitFor();
    await page.getByRole('button', { name: 'Routines' }).click();
    await page.locator('img[src*="web-routines"]').waitFor();
    const broken = await page.evaluate(
      () => [...document.images].filter(image => image.complete && !image.naturalWidth).length
    );
    assert.equal(broken, 0);
  },
};

const lifecycle: Scenario = {
  name: 'account sign up to sign out',
  run: async world => {
    const page = await world.page();
    const email = world.newEmail();
    await register(page, email);
    await signIn(page, email, FIRST_PASSWORD);
    await page.getByText('Email not verified').waitFor();
    await page.goto(await emailedLink(email, 'verify-email'));
    await page.getByText('verified successfully').waitFor();
    await resetPassword(page, email);
    await signIn(page, email, FIRST_PASSWORD);
    await page.getByText('Invalid email or password').waitFor();
    await signIn(page, email, SECOND_PASSWORD);
    await page.waitForURL('**/app');
    await world.reloadWhenSaved(page);
    await page.getByTitle('Settings').click();
    await page.getByRole('button', { name: 'Logout' }).click();
    await page.locator('.landing-icon').waitFor();
    await page.goto(`${WEB_URL}/app`);
    await page.locator('.landing-icon').waitFor();
  },
};

const expiredToken: Scenario = {
  name: 'account expired token returns to login',
  expectedErrors: /Authentication required/,
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    await page.evaluate(() => localStorage.setItem('token', 'expired'));
    await page.goto(`${WEB_URL}/app`);
    await page.waitForURL('**/login');
    assert.equal(await page.evaluate(() => localStorage.getItem('token')), null);
  },
};

const preferences: Scenario = {
  name: 'account preferences',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/settings');
    await page.getByText(account.email).waitFor();
    await page.getByTitle(/Switch to/).click();
    assert.equal(await page.locator('html.dark-theme').count(), 1);
    const saved = page.waitForResponse(response =>
      (response.request().postData() ?? '').includes(operationIds.updateAccentColor)
    );
    await page.getByTitle('Purple').click();
    await saved;
    const moved = page.waitForResponse(response =>
      (response.request().postData() ?? '').includes(operationIds.updateTimezone)
    );
    await page.locator('.timezone-trigger').click();
    await page.getByPlaceholder('Search timezones...').fill('nowhere');
    await page.getByText('No timezones found').waitFor();
    await page.getByPlaceholder('Search timezones...').fill('new york');
    await page.locator('.timezone-option').click();
    await moved;
    const { me } = await request<{ me: { accentColor: string; timezone: string } }>(
      'query { me { accentColor timezone } }',
      {},
      account.token
    );
    assert.deepEqual(me, { accentColor: '#9C27B0', timezone: 'America/New_York' });
  },
};

const headerColors: Scenario = {
  name: 'account header text follows the accent colour',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/settings');
    const colorsOf = (selector: string): Promise<string[]> =>
      page
        .locator(selector)
        .evaluateAll(found => found.map(element => getComputedStyle(element).color));
    for (const [accent, text] of [
      ['#fff176', 'rgb(0, 0, 0)'],
      ['#ff9800', 'rgb(255, 255, 255)'],
      ['#ffffff', 'rgb(0, 0, 0)'],
    ]) {
      await page.locator('.custom-swatch input').evaluate((input, value) => {
        (input as HTMLInputElement).value = value;
        input.dispatchEvent(new Event('input', { bubbles: true }));
      }, accent);
      await page.waitForTimeout(300);
      assert.deepEqual(await colorsOf('.app-header h1, .app-header .btn-icon'), [text, text]);
    }
    await world.saved(page);
    await page.getByTitle('Back to Todos').click();
    await page.getByTitle('Next Day').waitFor();
    await page.waitForTimeout(300);
    const colors = await colorsOf('.app-header h1, .app-header button');
    assert.ok(colors.length > 10);
    assert.ok(
      colors.every(color => /^rgba?\(0, 0, 0/.test(color)),
      colors.join(' ')
    );
  },
};

const dataMove: Scenario = {
  name: 'account export and import',
  run: async world => {
    const account = await world.account();
    await edit(account.token, 'createLaterList', { listName: 'Films' });
    const page = await world.signedIn(account, '/settings');
    const download = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export' }).click();
    const file = await (await download).path();
    assert.equal(JSON.parse(readFileSync(file, 'utf8')).laterLists[0].listName, 'Films');
    await page.locator('input[type=file]').setInputFiles(file);
    await page.getByText('No workspaces found in TeuxDeux export').waitFor();
    const other = await world.signedIn(await world.account(), '/settings');
    await other.locator('select').selectOption('TODUE');
    await other.locator('input[type=file]').setInputFiles(file);
    await other.getByText('Import completed successfully').waitFor();
    await other.getByText('Lists: 1').waitFor();
  },
};

export const accountScenarios = [
  landing,
  lifecycle,
  expiredToken,
  preferences,
  headerColors,
  dataMove,
];
