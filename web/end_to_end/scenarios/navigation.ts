import assert from 'node:assert/strict';
import type { Page } from 'playwright-core';
import { request, textsBecome, WEB_URL, type Scenario } from '../harness.ts';
import { add, column, item, texts, TODAY } from './todos.ts';

const CONFIRM_EXPIRED_MS = 3_300;

const tab = (page: Page, name: string) => page.locator('.header-tab', { hasText: name });

const collection = async (token: string): Promise<{ listId: number; routineId: number }> => {
  const create = `mutation {
    first: createLaterList(listName: "Books") { id }
    second: createLaterList(listName: "Films") { id }
    routine: createRoutine(name: "Morning") { id }
  }`;
  const created = await request<Record<string, { id: number }>>(create, {}, token);
  const step = 'mutation ($id: Int!) { createRoutineStep(routineId: $id, text: "wake") { id } }';
  await request(step, { id: created.routine.id }, token);
  return { listId: created.second.id, routineId: created.routine.id };
};

const history: Scenario = {
  name: 'navigation back button and reloads',
  run: async world => {
    const account = await world.account();
    const { listId, routineId } = await collection(account.token);
    const page = await world.signedIn(account, '/');
    await page.waitForURL('**/app');
    await tab(page, 'Later').click();
    await page.locator('.list-detail-title', { hasText: 'Books' }).waitFor();
    await page.locator('.sidebar-list-item', { hasText: 'Films' }).click();
    await page.waitForURL(`**/later/${listId}`);
    await page.reload();
    await page.locator('.list-detail-title', { hasText: 'Films' }).waitFor();
    await tab(page, 'Routines').click();
    await page.waitForURL(`**/routines/${routineId}`);
    await page.getByRole('button', { name: 'Start' }).click();
    await page.waitForURL('**/execute');
    await page.reload();
    await page.locator('.current-step-text', { hasText: 'wake' }).waitFor();
    await page.goBack();
    await page.getByRole('button', { name: 'Continue' }).waitFor();
    await page.goBack();
    await page.locator('.list-detail-title', { hasText: 'Films' }).waitFor();
    await page.goBack();
    await page.locator('.todos-container').waitFor();
    await page.goForward();
    await page.locator('.list-detail-title', { hasText: 'Films' }).waitFor();
    await page.getByTitle('Settings').click();
    await page.reload();
    await page.getByTitle('Back to Todos').click();
    await page.waitForURL('**/app');
    await page.goto(`${WEB_URL}/nowhere`);
    await page.waitForURL('**/app');
  },
};

const signedOut: Scenario = {
  name: 'navigation between signed out pages',
  expectedErrors: /Authentication required/,
  run: async world => {
    const page = await world.page();
    await page.goto(`${WEB_URL}/routines/5`);
    await page.locator('.landing-icon').waitFor();
    await page.getByRole('link', { name: 'Get Started' }).click();
    await page.getByRole('link', { name: 'Sign in' }).click();
    await page.getByRole('link', { name: 'Forgot password?' }).click();
    await page.getByRole('link', { name: 'Back to Sign In' }).click();
    await page.waitForURL('**/login');
    await page.goto(`${WEB_URL}/verify-email`);
    await page.getByText('No token provided').waitFor();
    await page.goto(`${WEB_URL}/verify-email?token=wrong`);
    await page.locator('.error-container a.btn-primary').waitFor();
    await page.goto(`${WEB_URL}/reset-password`);
    await page.getByRole('link', { name: 'Request New Reset Link' }).click();
    await page.waitForURL('**/forgot-password');
    const account = await world.account();
    const signedIn = await world.signedIn(account, '/app');
    await signedIn.evaluate(() => localStorage.setItem('token', 'expired'));
    await signedIn.goto(`${WEB_URL}/later`);
    await signedIn.waitForURL('**/login');
    await signedIn.fill('#email', account.email);
    await signedIn.fill('#password', account.password);
    await signedIn.locator('#password').press('Enter');
    await signedIn.waitForURL('**/app');
    await signedIn.locator('.todos-container').waitFor();
  },
};

const isGone = (page: Page, selector: string): Promise<void> =>
  page.locator(selector).waitFor({ state: 'detached' });

const dialogs: Scenario = {
  name: 'navigation dialogs and menus close',
  run: async world => {
    const account = await world.account();
    await collection(account.token);
    const page = await world.signedIn(account, '/later');
    const corner = { position: { x: 5, y: 5 } };
    const open = () => page.getByTitle('New list').click();
    await open();
    await page.locator('#create-name').press('Escape');
    await isGone(page, '.modal-overlay');
    await open();
    await page.getByRole('button', { name: 'Cancel' }).click();
    await isGone(page, '.modal-overlay');
    await open();
    await page.locator('.modal-header').click();
    await page.locator('.modal-overlay').click(corner);
    await isGone(page, '.modal-overlay');
    await tab(page, 'Routines').click();
    await page.getByRole('button', { name: 'Edit Schedule' }).click();
    await page.keyboard.press('Escape');
    await page.locator('.schedule-modal .btn-close').click();
    await isGone(page, '.modal-overlay');
    await tab(page, 'Now').click();
    await page.getByTitle('Pick a date').click();
    await page.keyboard.press('Escape');
    await isGone(page, '.calendar-picker');
    await page.getByTitle('Pick a date').click();
    await page.locator('.todos-container').click(corner);
    await isGone(page, '.calendar-picker');
    await page.getByTitle('Settings').click();
    await page.locator('.timezone-trigger').click();
    await page.locator('.user-profile-section').click();
    await isGone(page, '.timezone-dropdown');
  },
};

const confirmation: Scenario = {
  name: 'navigation confirm buttons need a second click',
  run: async world => {
    const account = await world.account();
    await collection(account.token);
    const page = await world.signedIn(account, '/routines');
    await page.getByTitle('Delete step').click();
    await page.getByTitle('Click again to confirm').waitFor();
    await page.waitForTimeout(CONFIRM_EXPIRED_MS);
    assert.equal(await page.getByTitle('Click again to confirm').count(), 0);
    await textsBecome(page.locator('.routine-step-item .step-text'), ['wake']);
    await tab(page, 'Later').click();
    page.once('dialog', dialog => dialog.dismiss());
    await page.locator('.sidebar-list-item').first().getByTitle('Delete').click();
    await textsBecome(page.locator('.sidebar-list-name'), ['Books', 'Films']);
    await tab(page, 'Now').click();
    await add(column(page, TODAY), 'milk');
    await tab(page, 'Later').click();
    await tab(page, 'Now').click();
    await textsBecome(texts(page), ['milk']);
    await item(page, 'milk').waitFor();
  },
};

export const navigationScenarios = [history, signedOut, dialogs, confirmation];
