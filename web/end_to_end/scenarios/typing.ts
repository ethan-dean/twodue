import assert from 'node:assert/strict';
import type { Locator, Page } from 'playwright-core';
import { request, textsBecome, type Account, type Scenario, type World } from '../harness.ts';
import { add, column, item, texts, TODAY } from './todos.ts';

const CURSOR = 3;

const beginTyping = async (input: Locator, text: string): Promise<void> => {
  await input.fill(text);
  await input.evaluate(
    (element, cursor) => (element as HTMLInputElement).setSelectionRange(cursor, cursor),
    CURSOR
  );
};

const isStillTyping = async (input: Locator, text: string): Promise<void> => {
  const state = await input.evaluate(element => ({
    text: (element as HTMLInputElement).value,
    cursor: (element as HTMLInputElement).selectionStart,
    isFocused: document.activeElement === element,
  }));
  assert.deepEqual(state, { text, cursor: CURSOR, isFocused: true });
};

const todoTyping: Scenario = {
  name: 'typing in todos survives live changes',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = column(await world.signedIn(account, '/app'), TODAY);
    const today = column(page, TODAY);
    await add(other, 'milk');
    await item(today, 'milk').waitFor();
    const adding = today.getByPlaceholder('Add a todo...');
    await beginTyping(adding, 'half typed');
    await add(other, 'bread');
    await textsBecome(texts(today), ['milk', 'bread']);
    await isStillTyping(adding, 'half typed');
    await item(today, 'milk').locator('.todo-text').dblclick();
    const editing = today.locator('.todo-edit-input');
    await beginTyping(editing, 'milk and honey');
    await add(other, 'eggs');
    await item(today, 'eggs').waitFor();
    await isStillTyping(editing, 'milk and honey');
    await item(other, 'bread').getByTitle('Delete').click();
    await textsBecome(texts(today), ['eggs']);
    await isStillTyping(editing, 'milk and honey');
    await editing.press('Enter');
    await textsBecome(texts(other), ['milk and honey', 'eggs']);
  },
};

const prepared = async (world: World, account: Account): Promise<void> => {
  const { token } = account;
  const list = await request<{ createLaterList: { id: number } }>(
    'mutation { createLaterList(listName: "Films") { id } }',
    {},
    token
  );
  const routine = await request<{ createRoutine: { id: number } }>(
    'mutation { createRoutine(name: "Morning") { id } }',
    {},
    token
  );
  const addItem = `mutation ($id: Int!, $text: String!) {
    createLaterListTodo(listId: $id, text: $text) { id }
  }`;
  const addStep = `mutation ($id: Int!, $text: String!) {
    createRoutineStep(routineId: $id, text: $text) { id }
  }`;
  for (const text of ['Heat', 'Alien']) {
    await request(addItem, { id: list.createLaterList.id, text }, token);
    await request(addStep, { id: routine.createRoutine.id, text }, token);
  }
  assert.equal(world.errors.length, 0);
};

const collectionTyping: Scenario = {
  name: 'typing in lists and routines survives live changes',
  run: async world => {
    const account = await world.account();
    await prepared(world, account);
    const page = await world.signedIn(account, '/later');
    const other = await world.signedIn(account, '/later');
    const adding = page.getByPlaceholder('Add an item...');
    await beginTyping(adding, 'half typed');
    await other.getByPlaceholder('Add an item...').fill('Jaws');
    await other.getByPlaceholder('Add an item...').press('Enter');
    await textsBecome(texts(page), ['Heat', 'Alien', 'Jaws']);
    await isStillTyping(adding, 'half typed');
    for (const tab of [page, other]) {
      await tab.getByRole('button', { name: 'Routines', exact: true }).click();
      await textsBecome(tab.locator('.routine-step-item .step-text'), ['Heat', 'Alien']);
    }
    await page.locator('.step-text', { hasText: 'Heat' }).click();
    const step = page.locator('.step-edit input');
    await beginTyping(step, 'Heat again');
    await other.getByPlaceholder('Add a step...').fill('Jaws');
    await other.getByPlaceholder('Add a step...').press('Enter');
    await page.locator('.step-text', { hasText: 'Jaws' }).waitFor();
    await isStillTyping(step, 'Heat again');
    await step.press('Enter');
    await textsBecome(other.locator('.routine-step-item .step-text'), [
      'Heat again',
      'Alien',
      'Jaws',
    ]);
  },
};

const todoKeys: Scenario = {
  name: 'typing keys and clicking away in todos',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    const today = column(page, TODAY);
    const adding = today.getByPlaceholder('Add a todo...');
    await adding.fill('discarded');
    await adding.press('Escape');
    assert.equal(await adding.inputValue(), '');
    await add(today, 'milk');
    await item(today, 'milk').getByTitle('Edit').click();
    await today.locator('.todo-edit-input').fill('bread');
    await page.locator('.header-content h1').click();
    await textsBecome(texts(today), ['bread']);
    await item(today, 'bread').getByTitle('Edit').click();
    await today.locator('.todo-edit-input').fill('   ');
    await today.locator('.todo-edit-input').press('Enter');
    await textsBecome(texts(today), ['bread']);
    await world.reloadWhenSaved(page);
    await textsBecome(texts(today), ['bread']);
    await item(today, 'bread').locator('input[type=checkbox]').click();
    await today.locator('.todo-item.completed').waitFor();
    assert.equal(await item(today, 'bread').getByTitle('Edit').count(), 0);
  },
};

const listKeys = async (page: Page): Promise<void> => {
  const edit = page.locator('.sidebar-list-edit-input');
  await page.getByTitle('Rename').click();
  await edit.fill('Discarded');
  await edit.press('Escape');
  await textsBecome(page.locator('.sidebar-list-name'), ['Films']);
  await page.getByTitle('Rename').click();
  await edit.fill('Movies');
  await page.locator('.list-detail-title').click();
  await textsBecome(page.locator('.sidebar-list-name'), ['Movies']);
  await textsBecome(page.locator('.list-detail-title'), ['Movies']);
};

const routineKeys = async (page: Page): Promise<void> => {
  const step = page.locator('.step-edit');
  const names = page.locator('.routine-step-item .step-text');
  await names.first().click();
  await step.locator('input').fill('Discarded');
  await page.locator('.schedule-summary').click();
  await step.locator('button').nth(1).click();
  await textsBecome(names, ['Heat', 'Alien']);
  await names.first().click();
  await step.locator('input').fill('Ronin');
  await step.locator('button').nth(0).click();
  await textsBecome(names, ['Ronin', 'Alien']);
  await page.locator('.step-notes-display').first().click();
  await page.getByPlaceholder('Add notes...').fill('discarded');
  await page.getByPlaceholder('Add notes...').press('Escape');
  await page.locator('.step-notes-display').first().click();
  assert.equal(await page.getByPlaceholder('Add notes...').inputValue(), '');
  await page.getByRole('button', { name: 'Cancel' }).click();
  await page.locator('.routine-name-display').click();
  await page.locator('.routine-name-edit input').fill('Discarded');
  await page.locator('.routine-name-edit input').press('Escape');
  await textsBecome(page.locator('.routine-name-display'), ['Morning']);
};

const collectionKeys: Scenario = {
  name: 'typing keys and clicking away in lists and routines',
  run: async world => {
    const account = await world.account();
    await prepared(world, account);
    const page = await world.signedIn(account, '/later');
    await listKeys(page);
    await page.getByRole('button', { name: 'Routines', exact: true }).click();
    await routineKeys(page);
  },
};

export const typingScenarios = [todoTyping, collectionTyping, todoKeys, collectionKeys];
