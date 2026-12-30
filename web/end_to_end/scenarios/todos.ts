import type { Locator, Page } from 'playwright-core';
import { drag, emptied, textsBecome, type Scenario } from '../harness.ts';

export const TODAY = 1;
export const TOMORROW = 2;

export const column = (page: Page, day: number): Locator => page.locator('.day-column').nth(day);

export const item = (scope: Page | Locator, text: string): Locator =>
  scope.locator('.todo-item:not(.inline-add-todo)', { hasText: text });

export const texts = (scope: Page | Locator): Locator =>
  scope.locator('.todo-item:not(.inline-add-todo) .todo-text');

export const add = async (scope: Page | Locator, text: string): Promise<void> => {
  const input = scope.getByPlaceholder('Add a todo...');
  await input.fill(text);
  await input.press('Enter');
  await emptied(input);
};

const editing: Scenario = {
  name: 'todos change live in a second browser',
  run: async world => {
    const account = await world.account();
    const first = await world.signedIn(account, '/app');
    const second = await world.signedIn(account, '/app');
    await add(column(first, TODAY), 'milk');
    await item(second, 'milk').waitFor();
    await item(first, 'milk').locator('input[type=checkbox]').click();
    await second.locator('.todo-item.completed', { hasText: 'milk' }).waitFor();
    await item(first, 'milk').locator('input[type=checkbox]').click();
    await second.locator('.todo-item:not(.completed)', { hasText: 'milk' }).waitFor();
    await item(first, 'milk').locator('.todo-text').dblclick();
    await first.locator('.todo-edit-input').fill('bread');
    await first.locator('.todo-edit-input').press('Enter');
    await item(second, 'bread').waitFor();
    await item(first, 'bread').locator('.todo-text').dblclick();
    await first.locator('.todo-edit-input').fill('discarded');
    await first.locator('.todo-edit-input').press('Escape');
    await textsBecome(texts(first), ['bread']);
    await item(first, 'bread').getByTitle('Delete').click();
    await textsBecome(texts(second), []);
    await textsBecome(texts(first), []);
  },
};

const reordering: Scenario = {
  name: 'todos reorder and move between days by dragging',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const today = column(page, TODAY);
    const tomorrow = column(page, TOMORROW);
    for (const text of ['one', 'two', 'three']) await add(today, text);
    await drag(page, item(today, 'one'), item(today, 'three'));
    await textsBecome(texts(today), ['two', 'three', 'one']);
    await drag(page, item(today, 'two'), tomorrow.locator('.day-header'));
    await textsBecome(texts(tomorrow), ['two']);
    await drag(page, item(today, 'three'), item(tomorrow, 'two'));
    await textsBecome(texts(tomorrow), ['two', 'three']);
    await world.reloadWhenSaved(page);
    await textsBecome(texts(today), ['one']);
    await textsBecome(texts(tomorrow), ['two', 'three']);
  },
};

const emptyArea: Scenario = {
  name: 'todos drop on the empty part of a day',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    const today = column(page, TODAY);
    for (const text of ['one', 'two', 'three', 'four']) await add(today, text);
    const yesterday = column(page, 0);
    await drag(page, item(today, 'four'), yesterday);
    await textsBecome(texts(yesterday), ['four']);
    await textsBecome(texts(today), ['one', 'two', 'three']);
  },
};

const picker: Scenario = {
  name: 'todos move with the date picker',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    await add(column(page, TODAY), 'dentist');
    const date = new Date();
    date.setDate(date.getDate() + 1);
    await item(page, 'dentist').getByTitle('Move to date').click();
    await page.locator('.todo-date-picker').press('Escape');
    await page.locator('.todo-date-picker').waitFor({ state: 'detached' });
    await item(page, 'dentist').getByTitle('Move to date').click();
    if (date.getDate() === 1) await page.getByTitle('Next month').click();
    await page
      .locator('.todo-date-picker .calendar-day:not(.calendar-day-outside)')
      .nth(date.getDate() - 1)
      .click();
    await textsBecome(texts(column(page, TOMORROW)), ['dentist']);
    await textsBecome(texts(column(page, TODAY)), []);
  },
};

const navigation: Scenario = {
  name: 'todos date navigation and view modes',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    await add(column(page, TODAY), 'anchor');
    await page.getByTitle('Next Day').click();
    await textsBecome(texts(column(page, 0)), ['anchor']);
    await page.getByTitle('Next 3 Days').click();
    await textsBecome(texts(page), []);
    await page.getByRole('button', { name: 'Today' }).click();
    await textsBecome(texts(column(page, TODAY)), ['anchor']);
    for (const days of [5, 7]) {
      await page.locator('.btn-header-view', { hasText: String(days) }).click();
      await page
        .locator('.day-column')
        .nth(days - 1)
        .waitFor();
    }
    await page.locator('.btn-header-view', { hasText: '1' }).click();
    await page.locator('.single-day-view').waitFor();
    await add(page, 'second');
    await drag(page, item(page, 'anchor'), item(page, 'second'));
    await textsBecome(texts(page), ['second', 'anchor']);
    await page.getByTitle('Pick a date').click();
    await page.getByTitle('Next month').click();
    await page.locator('.calendar-day:not(.calendar-day-outside)').nth(14).click();
    await page.locator('.single-day-view h3', { hasText: '15' }).waitFor();
    await textsBecome(texts(page), []);
  },
};

export const todoScenarios = [editing, reordering, emptyArea, picker, navigation];
