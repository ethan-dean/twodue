import type { Locator, Page } from 'playwright-core';
import { textsBecome, type Scenario } from '../harness.ts';
import { add, item, texts } from './todos.ts';

const PHONE = { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true };
const LONG_PRESS_MS = 700;

const longPress = async (page: Page, target: Locator): Promise<void> => {
  await target.dispatchEvent('touchstart');
  await page.waitForTimeout(LONG_PRESS_MS);
  await target.dispatchEvent('touchend');
  await page.locator('.todo-in-move-mode').waitFor();
};

const phone: Scenario = {
  name: 'mobile day view reorders and moves by long press',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app', PHONE);
    await page.locator('.single-day-view').waitFor();
    for (const text of ['one', 'two', 'three']) await add(page, text);
    await longPress(page, item(page, 'one'));
    await page.locator('.reorder-target:not(.hidden)').last().click();
    await textsBecome(texts(page), ['two', 'three', 'one']);
    await longPress(page, item(page, 'two'));
    await page.locator('.date-item.selected + .date-item').click({ force: true });
    await textsBecome(texts(page), ['three', 'one']);
    await page.locator('.date-item.selected + .date-item').click();
    await textsBecome(texts(page), ['two']);
    await page.getByRole('button', { name: 'Today' }).click();
    await textsBecome(texts(page), ['three', 'one']);
  },
};

const sidebar: Scenario = {
  name: 'mobile sidebar opens lists',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/later', PHONE);
    await page.getByRole('button', { name: 'Create Your First List' }).click();
    await page.getByPlaceholder('e.g., Movies to Watch').fill('Films');
    await page.locator('.modal-content .btn-primary').click();
    await page.locator('.list-detail-title', { hasText: 'Films' }).waitFor();
    await page.getByTitle('Toggle sidebar').click();
    await page.locator('.lists-sidebar.open .sidebar-list-item', { hasText: 'Films' }).waitFor();
  },
};

export const mobileScenarios = [phone, sidebar];
