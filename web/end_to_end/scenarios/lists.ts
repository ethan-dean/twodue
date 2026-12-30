import type { Page } from 'playwright-core';
import { drag, textsBecome, type Scenario } from '../harness.ts';
import { item, texts } from './todos.ts';

const createList = async (page: Page, name: string): Promise<void> => {
  await page.getByTitle('New list').click();
  await page.getByPlaceholder('e.g., Movies to Watch').fill(name);
  await page.locator('.modal-content .btn-primary').click();
};

const add = async (page: Page, text: string): Promise<void> => {
  const input = page.getByPlaceholder('Add an item...');
  await input.fill(text);
  await input.press('Enter');
  await item(page, text).waitFor();
};

const lists: Scenario = {
  name: 'lists create rename and delete live',
  run: async world => {
    const account = await world.account();
    const first = await world.signedIn(account, '/later');
    const second = await world.signedIn(account, '/later');
    await createList(first, 'Films');
    await second.locator('.sidebar-list-item', { hasText: 'Films' }).waitFor();
    await createList(first, 'Films');
    await first
      .locator('.modal-content')
      .getByText('A list with this name already exists')
      .waitFor();
    await first.locator('.btn-close').click();
    await first.locator('.sidebar-list-item').getByTitle('Rename').click();
    await first.locator('.sidebar-list-edit-input').fill('Movies');
    await first.locator('.sidebar-list-edit-input').press('Enter');
    await textsBecome(second.locator('.sidebar-list-name'), ['Movies']);
    first.once('dialog', dialog => dialog.accept());
    await first.locator('.sidebar-list-item').getByTitle('Delete').click();
    await second.getByText('Create a list to get started').waitFor();
  },
};

const items: Scenario = {
  name: 'lists items change live',
  run: async world => {
    const account = await world.account();
    const first = await world.signedIn(account, '/later');
    await createList(first, 'Films');
    await first.locator('.list-detail-title', { hasText: 'Films' }).waitFor();
    const second = await world.signedIn(account, '/later');
    for (const text of ['Heat', 'Alien', 'Jaws']) await add(first, text);
    await textsBecome(texts(second), ['Heat', 'Alien', 'Jaws']);
    await drag(first, item(first, 'Heat'), item(first, 'Jaws'));
    for (const page of [first, second]) await textsBecome(texts(page), ['Alien', 'Jaws', 'Heat']);
    await item(first, 'Alien').locator('input[type=checkbox]').click();
    for (const page of [first, second]) await textsBecome(texts(page), ['Jaws', 'Heat', 'Alien']);
    await item(first, 'Alien').locator('input[type=checkbox]').click();
    await textsBecome(second.locator('.todo-item.completed'), []);
    await item(first, 'Heat').locator('.todo-text').dblclick();
    await first.locator('.todo-edit-input').fill('Ronin');
    await first.locator('.todo-edit-input').press('Enter');
    for (const page of [first, second]) await textsBecome(texts(page), ['Jaws', 'Ronin', 'Alien']);
    await item(first, 'Ronin').getByTitle('Delete').click();
    for (const page of [first, second]) await textsBecome(texts(page), ['Jaws', 'Alien']);
  },
};

export const listScenarios = [lists, items];
