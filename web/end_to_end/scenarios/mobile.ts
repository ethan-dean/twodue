import assert from 'node:assert/strict';
import type { Locator, Page } from 'playwright-core';
import { textsBecome, type Scenario } from '../harness.ts';
import { add, item, texts } from './todos.ts';

const PHONE = { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true };
const LONG_PRESS_MS = 700;
const STRIP_SETTLED_MS = 700;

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

const steady: Scenario = {
  name: 'mobile press and hold never starts dragging',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app', PHONE);
    for (const text of ['one', 'two']) await add(page, text);
    const box = await item(page, 'one').boundingBox();
    assert.ok(box, 'the row is visible');
    const start = { x: box.x + 80, y: box.y + box.height / 2 };
    const session = await page.context().newCDPSession(page);
    const touch = (type: 'touchStart' | 'touchMove' | 'touchEnd', points: (typeof start)[]) =>
      session.send('Input.dispatchTouchEvent', { type, touchPoints: points });
    await touch('touchStart', [start]);
    await touch('touchMove', [{ x: start.x, y: start.y + 12 }]);
    await page.waitForTimeout(100);
    assert.equal(await page.locator('.drag-preview').count(), 0);
    await page.locator('.todo-in-move-mode').waitFor();
    assert.equal(await page.locator('.drag-preview').count(), 0);
    await touch('touchEnd', []);
    await page.locator('.reorder-target:not(.hidden)').last().click();
    await textsBecome(texts(page), ['two', 'one']);
  },
};

const isCentred = (page: Page): Promise<boolean> =>
  page.locator('.carousel-scroll-container').evaluate(container => {
    const selected = container.querySelector('.date-item.selected')!.getBoundingClientRect();
    const strip = container.getBoundingClientRect();
    const middle = strip.left + strip.width / 2;
    return Math.abs(selected.left + selected.width / 2 - middle) < 3;
  });

const strip: Scenario = {
  name: 'mobile date strip and leaving move mode',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app', PHONE);
    await add(page, 'one');
    await longPress(page, item(page, 'one'));
    assert.equal(await page.locator('.date-item.move-mode').count(), 61);
    assert.equal(await page.getByPlaceholder('Add a todo...').count(), 0);
    await item(page, 'one').dispatchEvent('click');
    await item(page, 'one').dispatchEvent('click');
    await page.locator('.todo-in-move-mode').waitFor({ state: 'detached' });
    await page.getByPlaceholder('Add a todo...').waitFor();
    for (let step = 0; step < 3; step += 1) {
      const number = await page.locator('.date-item.selected + .date-item').innerText();
      await page.locator('.date-item.selected + .date-item').click();
      await page.locator('.date-item.selected', { hasText: number.split('\n')[0] }).waitFor();
      await page.waitForTimeout(STRIP_SETTLED_MS);
      assert.ok(await isCentred(page), 'the selected date is in the middle');
    }
    await textsBecome(texts(page), []);
    await page.getByRole('button', { name: 'Today' }).click();
    await textsBecome(texts(page), ['one']);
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

export const mobileScenarios = [phone, steady, strip, sidebar];
