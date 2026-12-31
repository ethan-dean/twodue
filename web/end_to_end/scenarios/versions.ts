import assert from 'node:assert/strict';
import type { Page, Route, WebSocketRoute } from 'playwright-core';
import operationIds from '../../src/services/operations.json' with { type: 'json' };
import {
  delay,
  edit,
  Gate,
  SYNC_ICON_ERROR,
  textsBecome,
  type Operation,
  type Scenario,
} from '../harness.ts';
import { add, column, item, texts, TODAY, TOMORROW } from './todos.ts';

const CONFLICT = 'The data was modified by another request. Please try again.';
const UNREACHABLE = 'Could not reach the server. Please try again.';
const CONFLICT_ERRORS = /The change failed/;
const NETWORK_ERRORS = /The change failed|Failed to load|net::ERR_/;
const QUICK_CHANGES = 25;
const ICON_MS_MIN = 300;
const ICON_MS_MAX = 1_000;

const answer = (
  page: Page,
  operation: Operation,
  handle: (route: Route) => Promise<void>
): Promise<unknown> =>
  page.route('**/graphql', async route => {
    const { id } = route.request().postDataJSON().extensions;
    if (id === operationIds[operation]) await handle(route);
    else await route.fallback();
  });

const countReads = (page: Page): (() => number) => {
  let reads = 0;
  page.on('request', request => {
    if ((request.postData() ?? '').includes(operationIds.todos)) reads += 1;
  });
  return () => reads;
};

const banner = (page: Page, text: string): Promise<void> =>
  page.locator('.error-banner', { hasText: text }).waitFor();

const muted = async (page: Page, isDropped: (text: string) => boolean): Promise<void> => {
  await page.routeWebSocket('**/ws', (socket: WebSocketRoute) => {
    const server = socket.connectToServer();
    socket.onMessage(message => server.send(message));
    server.onMessage(message => {
      if (!isDropped(String(message))) socket.send(message);
    });
  });
  await page.reload();
  await column(page, TODAY).waitFor();
};

const twoTabs: Scenario = {
  name: 'versions of two tabs stay the same',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = await world.signedIn(account, '/app');
    await add(column(page, TODAY), 'milk');
    await item(other, 'milk').waitFor();
    await item(other, 'milk').locator('input[type=checkbox]').click();
    await page.locator('.todo-item.completed', { hasText: 'milk' }).waitFor();
    await add(column(other, TODAY), 'read every day');
    await textsBecome(texts(column(page, TOMORROW)), ['read']);
    page.once('dialog', dialog => dialog.dismiss());
    await item(column(page, TOMORROW), 'read').getByTitle('Delete').click();
    await textsBecome(texts(column(other, TOMORROW)), []);
    await textsBecome(texts(column(other, TODAY)), ['read', 'milk']);
  },
};

const together: Scenario = {
  name: 'versions let one of two tabs win',
  expectedErrors: CONFLICT_ERRORS,
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = await world.signedIn(account, '/app');
    const [first, second] = [
      await Gate.on(page, ['createTodo']),
      await Gate.on(other, ['createTodo']),
    ];
    await add(column(page, TODAY), 'milk');
    await add(column(other, TODAY), 'bread');
    await add(column(other, TODAY), 'eggs');
    await textsBecome(texts(other), ['bread', 'eggs']);
    await first.holds(1);
    await second.holds(1);
    await first.open();
    await world.saved(page);
    await second.open();
    await banner(other, CONFLICT);
    await textsBecome(texts(other), ['milk']);
    await textsBecome(texts(page), ['milk']);
    await textsBecome(page.locator('.error-banner'), []);
    await add(column(other, TODAY), 'jam');
    await textsBecome(texts(page), ['milk', 'jam']);
  },
};

const manyChanges: Scenario = {
  name: 'versions of many quick changes arrive in order',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = await world.signedIn(account, '/app');
    await world.saved(page);
    const reads = countReads(page);
    const names = Array.from({ length: QUICK_CHANGES }, (_, index) => `todo ${index + 1}`);
    const gate = await Gate.on(page, ['createTodo']);
    for (const name of names) await add(column(page, TODAY), name);
    await textsBecome(texts(page), names);
    await gate.open();
    await textsBecome(texts(other), names);
    await world.saved(page);
    assert.equal(reads(), 1, 'a burst is confirmed by one read');
    await textsBecome(texts(page), names);
  },
};

const mismatch: Scenario = {
  name: 'versions that match with other content show the sync icon',
  expectedErrors: new RegExp(SYNC_ICON_ERROR),
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    await add(column(page, TODAY), 'milk');
    await world.saved(page);
    assert.deepEqual(world.errors, []);
    await answer(page, 'updateTodoText', async route => {
      const response = await route.fetch();
      const result = await response.json();
      result.data.updateTodoText.text = 'wrong';
      await route.fulfill({ response, json: result });
    });
    const tabs = page.locator('.header-tabs');
    const before = await tabs.boundingBox();
    await item(page, 'milk').locator('.todo-text').dblclick();
    await page.locator('.todo-edit-input').fill('oat milk');
    await page.locator('.todo-edit-input').press('Enter');
    await page.locator('.sync-icon').waitFor();
    const started = Date.now();
    assert.deepEqual(await tabs.boundingBox(), before);
    await page.locator('.sync-icon').waitFor({ state: 'detached' });
    const shown_ms = Date.now() - started;
    assert.ok(shown_ms > ICON_MS_MIN && shown_ms < ICON_MS_MAX, `shown for ${shown_ms} ms`);
    await textsBecome(texts(page), ['oat milk']);
    assert.ok(world.errors.join().includes(SYNC_ICON_ERROR));
  },
};

const lostAnswer: Scenario = {
  name: 'versions after a lost answer match the server',
  expectedErrors: NETWORK_ERRORS,
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    let isLost = false;
    await answer(page, 'createTodo', async route => {
      if (isLost) return route.continue();
      isLost = true;
      await route.fetch();
      return route.abort();
    });
    await add(column(page, TODAY), 'milk');
    await banner(page, UNREACHABLE);
    await textsBecome(texts(page), ['milk']);
    await add(column(page, TODAY), 'bread');
    await textsBecome(texts(page), ['milk', 'bread']);
    await world.reloadWhenSaved(page);
    await textsBecome(texts(page), ['milk', 'bread']);
  },
};

const lostConnection: Scenario = {
  name: 'versions after a lost connection match the server',
  expectedErrors: NETWORK_ERRORS,
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    await add(column(page, TODAY), 'milk');
    await world.saved(page);
    await page.context().setOffline(true);
    await item(page, 'milk').locator('input[type=checkbox]').click();
    await banner(page, UNREACHABLE);
    await page.locator('.todo-item:not(.completed)', { hasText: 'milk' }).waitFor();
    await edit(account.token, 'createLaterList', { listName: 'Films' });
    await page.context().setOffline(false);
    await add(column(page, TODAY), 'bread');
    await textsBecome(texts(page), ['milk', 'bread']);
    await page.getByRole('button', { name: 'Later' }).click();
    await page.locator('.list-detail-title', { hasText: 'Films' }).waitFor();
  },
};

const missedEvent: Scenario = {
  name: 'versions that skip a number read everything again',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = await world.signedIn(account, '/app');
    let dropped = 0;
    await muted(page, text => {
      if (dropped > 0 || !text.includes('TODOS_CHANGED')) return false;
      dropped += 1;
      return true;
    });
    await delay(1_000);
    await add(column(other, TOMORROW), 'missed');
    await world.saved(other);
    await delay(500);
    assert.equal(dropped, 1);
    await textsBecome(texts(page), []);
    await add(column(other, TODAY), 'milk');
    await textsBecome(texts(column(page, TODAY)), ['milk']);
    await textsBecome(texts(column(page, TOMORROW)), ['missed']);
  },
};

const returning: Scenario = {
  name: 'versions are read again when returning to the tab',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    await muted(page, text => text.includes('"next"'));
    await world.saved(page);
    await edit(account.token, 'createRoutine', { name: 'Morning' });
    await edit(account.token, 'createLaterList', { listName: 'Films' });
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    await page.getByRole('button', { name: 'Later' }).click();
    await page.locator('.list-detail-title', { hasText: 'Films' }).waitFor();
    await page.getByRole('button', { name: 'Routines' }).click();
    await page.locator('.routine-name-display', { hasText: 'Morning' }).waitFor();
  },
};

export const versionScenarios = [
  twoTabs,
  together,
  manyChanges,
  mismatch,
  lostAnswer,
  lostConnection,
  missedEvent,
  returning,
];
