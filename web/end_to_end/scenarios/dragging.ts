import assert from 'node:assert/strict';
import type { Locator, Page } from 'playwright-core';
import { drag, request, textsBecome, type Account, type Scenario } from '../harness.ts';
import { column, item, texts, TODAY, TOMORROW } from './todos.ts';

const SCROLL_HOLD_MS = 1_500;
const TODOS_TALL = 30;

const datePure = (): string => {
  const now = new Date();
  const parts = [now.getMonth() + 1, now.getDate()].map(part => String(part).padStart(2, '0'));
  return [now.getFullYear(), ...parts].join('-');
};

export const createTodos = async (account: Account, names: string[]): Promise<void> => {
  const create = `mutation ($text: String!, $date: Date!) {
    createTodo(text: $text, assignedDate: $date) { id }
  }`;
  for (const text of names) await request(create, { text, date: datePure() }, account.token);
};

const pickUp = async (page: Page, target: Locator, distance: number): Promise<void> => {
  const box = await target.boundingBox();
  assert.ok(box, 'the row is visible');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 + distance, { steps: 5 });
};

const preview = (page: Page): Locator => page.locator('.drag-preview');

const feedback: Scenario = {
  name: 'dragging shows a preview and makes room',
  run: async world => {
    const account = await world.account();
    await createTodos(account, ['one', 'two', 'three']);
    const page = await world.signedIn(account, '/app');
    const today = column(page, TODAY);
    await item(today, 'three').waitFor();
    await pickUp(page, item(today, 'one'), 6);
    assert.equal(await preview(page).count(), 0);
    await page.mouse.up();
    await pickUp(page, item(today, 'one'), 70);
    assert.equal((await preview(page).innerText()).trim(), 'one');
    await today.locator('.todo-placeholder', { hasText: 'one' }).waitFor();
    const second = today.locator('.sortable-todo-wrapper', { hasText: 'two' });
    await page.waitForTimeout(300);
    const transform = await second.evaluate(element => (element as HTMLElement).style.transform);
    assert.match(transform, /translate3d\(0px, -\d/);
    await page.keyboard.press('Escape');
    await preview(page).waitFor({ state: 'detached' });
    await page.mouse.up();
    await textsBecome(texts(today), ['one', 'two', 'three']);
    await pickUp(page, item(today, 'three'), -70);
    await page.mouse.up();
    await textsBecome(texts(today), ['one', 'three', 'two']);
    await preview(page).waitFor({ state: 'detached' });
    assert.equal(await today.locator('.todo-placeholder').count(), 0);
  },
};

const sections: Scenario = {
  name: 'dragging keeps finished and unfinished apart',
  run: async world => {
    const account = await world.account();
    await createTodos(account, ['one', 'two', 'three', 'four']);
    const page = await world.signedIn(account, '/app');
    const today = column(page, TODAY);
    for (const text of ['three', 'four']) {
      await item(today, text).locator('input[type=checkbox]').click();
      await today.locator('.todo-item.completed', { hasText: text }).waitFor();
    }
    await textsBecome(texts(today), ['one', 'two', 'four', 'three']);
    await drag(page, item(today, 'one'), item(today, 'three'));
    await textsBecome(texts(today), ['one', 'two', 'four', 'three']);
    await drag(page, item(today, 'three'), item(today, 'four'));
    await textsBecome(texts(today), ['one', 'two', 'three', 'four']);
    await drag(page, item(today, 'one'), column(page, TOMORROW));
    await column(page, TOMORROW).locator('.todo-item', { hasText: 'one' }).waitFor();
    await textsBecome(texts(today), ['two', 'three', 'four']);
    await world.reloadWhenSaved(page);
    await textsBecome(texts(today), ['two', 'three', 'four']);
  },
};

const target: Scenario = {
  name: 'dragging highlights the day under it',
  run: async world => {
    const account = await world.account();
    await createTodos(account, ['one']);
    const page = await world.signedIn(account, '/app');
    const row = await item(page, 'one').boundingBox();
    const day = await column(page, TOMORROW).boundingBox();
    assert.ok(row && day, 'the row and the day are visible');
    await page.mouse.move(row.x + row.width / 2, row.y + row.height / 2);
    await page.mouse.down();
    await page.mouse.move(day.x + day.width / 2, day.y + day.height / 2, { steps: 10 });
    await page.locator('.day-column.drop-target-active').waitFor();
    const active = column(page, TOMORROW).and(page.locator('.drop-target-active'));
    assert.equal(await active.count(), 1);
    await page.mouse.up();
    await textsBecome(texts(column(page, TOMORROW)), ['one']);
    await page.locator('.drop-target-active').waitFor({ state: 'detached' });
  },
};

const scrolling: Scenario = {
  name: 'dragging scrolls near the edge',
  run: async world => {
    const account = await world.account();
    const names = Array.from({ length: TODOS_TALL }, (_, index) => `item ${index + 10}`);
    await createTodos(account, names);
    const page = await world.signedIn(account, '/app');
    const today = column(page, TODAY);
    await item(today, 'item 10').waitFor();
    await pickUp(page, item(today, 'item 10'), 40);
    const box = await item(today, 'item 10').boundingBox();
    await page.mouse.move(box!.x + box!.width / 2, 890, { steps: 10 });
    await page.waitForTimeout(SCROLL_HOLD_MS);
    assert.ok((await page.evaluate(() => window.scrollY)) > 300, 'the page scrolled');
    await page.mouse.up();
    await textsBecome(texts(today).first(), ['item 11']);
    const order = await texts(today).allInnerTexts();
    assert.ok(order.indexOf('item 10') > 12, 'the todo moved past the first screen');
  },
};

export const draggingScenarios = [feedback, sections, target, scrolling];
