import assert from 'node:assert/strict';
import type { Locator, Page } from 'playwright-core';
import { edit, Gate, textsBecome, type Scenario } from '../harness.ts';
import { add, column, item, texts, TODAY, TOMORROW } from './todos.ts';

const ROUNDS = 40;
const LISTENERS_GROWTH_MAX = 5;
const NODES_GROWTH_MAX = 200;
const NETWORK_ERRORS = /The change failed|Failed to load|net::ERR_FAILED/;

const marked = async (row: Locator): Promise<void> => {
  await row.evaluate(element => {
    element.setAttribute('data-marked', 'true');
  });
};

const slowAdds: Scenario = {
  name: 'instant todos while the server is slow',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = await world.signedIn(account, '/app');
    const today = column(page, TODAY);
    const gate = await Gate.on(page, ['createTodo']);
    await add(today, 'milk');
    await add(today, 'bread');
    await add(today, 'eggs');
    await textsBecome(texts(today), ['milk', 'bread', 'eggs']);
    await marked(item(today, 'milk'));
    await item(today, 'milk').locator('.todo-text').dblclick();
    await today.locator('.todo-edit-input').fill('oat milk');
    await today.locator('.todo-edit-input').press('Enter');
    await item(today, 'bread').locator('input[type=checkbox]').click();
    await item(today, 'eggs').getByTitle('Delete').click();
    await textsBecome(texts(today), ['oat milk', 'bread']);
    await today.locator('.todo-item.completed', { hasText: 'bread' }).waitFor();
    await item(today, 'oat milk').locator('.todo-text').dblclick();
    await today.locator('.todo-edit-input').fill('half typed');
    await gate.holds(1);
    await textsBecome(texts(other), []);
    await gate.open();
    await textsBecome(texts(column(other, TODAY)), ['oat milk', 'bread']);
    await column(other, TODAY).locator('.todo-item.completed', { hasText: 'bread' }).waitFor();
    assert.equal(await today.locator('.todo-edit-input').inputValue(), 'half typed');
    await today.locator('.todo-edit-input').press('Escape');
    assert.equal(await item(today, 'oat milk').getAttribute('data-marked'), 'true');
    await world.reloadWhenSaved(page);
    await textsBecome(texts(today), ['oat milk', 'bread']);
  },
};

const slowRecurring: Scenario = {
  name: 'instant recurring todos lose their phrase at once',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    const gate = await Gate.on(page, ['createTodo']);
    await add(column(page, TODAY), 'stretch EVERY other week ');
    await add(column(page, TOMORROW), 'read every day');
    await add(column(page, TODAY), 'write everyday');
    await textsBecome(texts(column(page, TODAY)), ['stretch', 'write everyday']);
    await item(page, 'stretch').getByTitle('Recurring').waitFor();
    await page.locator('.todo-item.virtual', { hasText: 'read' }).waitFor();
    assert.equal(await item(page, 'write').getByTitle('Recurring').count(), 0);
    await marked(item(page, 'read'));
    await gate.open();
    await textsBecome(texts(column(page, 2)), ['read']);
    await world.reloadWhenSaved(page);
    await textsBecome(texts(column(page, TODAY)), ['stretch', 'write everyday']);
    await textsBecome(texts(column(page, TOMORROW)), ['read']);
  },
};

const slowMove: Scenario = {
  name: 'instant moves of a todo before its id arrives',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    await add(column(page, TODAY), 'first');
    await item(page, 'first').waitFor();
    const gate = await Gate.on(page, ['createTodo']);
    await add(column(page, TODAY), 'second');
    await item(page, 'second').getByTitle('Move to date').click();
    const date = new Date();
    date.setDate(date.getDate() + 1);
    if (date.getDate() === 1) await page.getByTitle('Next month').click();
    await page
      .locator('.todo-date-picker .calendar-day:not(.calendar-day-outside)')
      .nth(date.getDate() - 1)
      .click();
    await textsBecome(texts(column(page, TOMORROW)), ['second']);
    await gate.open();
    await world.reloadWhenSaved(page);
    await textsBecome(texts(column(page, TODAY)), ['first']);
    await textsBecome(texts(column(page, TOMORROW)), ['second']);
  },
};

const failedAdd: Scenario = {
  name: 'instant add that fails is undone',
  expectedErrors: NETWORK_ERRORS,
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    const today = column(page, TODAY);
    await add(today, 'kept');
    await item(today, 'kept').waitFor();
    const gate = await Gate.on(page, ['createTodo']);
    await add(today, 'lost');
    await item(today, 'lost').locator('input[type=checkbox]').click();
    await item(today, 'kept').locator('input[type=checkbox]').click();
    await today.locator('.todo-item.completed', { hasText: 'kept' }).waitFor();
    await gate.holds(1);
    await gate.fail();
    await textsBecome(texts(today), ['kept']);
    await today.locator('.todo-item:not(.completed)', { hasText: 'kept' }).waitFor();
    await page
      .locator('.error-banner', { hasText: 'Could not reach the server. Please try again.' })
      .waitFor();
    assert.equal(await today.getByPlaceholder('Add a todo...').inputValue(), 'lost');
    await gate.open();
    await today.getByPlaceholder('Add a todo...').press('Enter');
    await textsBecome(texts(today), ['kept', 'lost']);
    await textsBecome(page.locator('.error-banner'), []);
    await world.reloadWhenSaved(page);
    await textsBecome(texts(today), ['kept', 'lost']);
  },
};

const staleRead: Scenario = {
  name: 'instant changes survive a read that started before them',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = await world.signedIn(account, '/app');
    await add(column(page, TODAY), 'milk');
    await item(other, 'milk').waitFor();
    const gate = await Gate.on(page, ['todos']);
    await add(column(other, TODAY), 'bread');
    await gate.holds(1);
    await item(page, 'milk').getByTitle('Delete').click();
    await textsBecome(texts(page), []);
    await gate.open();
    await textsBecome(texts(page), ['bread']);
    await textsBecome(texts(other), ['bread']);
  },
};

const itemsAndSteps: Scenario = {
  name: 'instant list items and routine steps',
  run: async world => {
    const account = await world.account();
    await edit(account.token, 'createLaterList', { listName: 'Films' });
    await edit(account.token, 'createRoutine', { name: 'Morning' });
    const page = await world.signedIn(account, '/later');
    const gate = await Gate.on(page, ['createLaterListTodo', 'createRoutineStep']);
    const adding = page.getByPlaceholder('Add an item...');
    for (const text of ['Heat', 'Alien', 'Jaws']) {
      await adding.fill(text);
      await adding.press('Enter');
    }
    await textsBecome(texts(page), ['Heat', 'Alien', 'Jaws']);
    await item(page, 'Alien').getByTitle('Delete').click();
    await item(page, 'Heat').locator('input[type=checkbox]').click();
    await textsBecome(texts(page), ['Jaws', 'Heat']);
    await page.getByRole('button', { name: 'Routines' }).click();
    const step = page.getByPlaceholder('Add a step...');
    for (const text of ['Shower', 'Coffee']) {
      await step.fill(text);
      await step.press('Enter');
    }
    await textsBecome(page.locator('.step-text'), ['Shower', 'Coffee']);
    await page.locator('.step-text', { hasText: 'Coffee' }).click();
    await page.locator('.step-edit input').fill('Tea');
    await page.locator('.step-edit input').press('Enter');
    await textsBecome(page.locator('.step-text'), ['Shower', 'Tea']);
    await gate.open();
    await world.reloadWhenSaved(page);
    await textsBecome(page.locator('.step-text'), ['Shower', 'Tea']);
    await page.getByRole('button', { name: 'Later' }).click();
    await textsBecome(texts(page), ['Jaws', 'Heat']);
  },
};

const dayLoading = (scope: Page | Locator): Locator => scope.locator('.day-loading');

const preloadedDays: Scenario = {
  name: 'preloaded days show at once and stay current',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    const other = await world.signedIn(account, '/app');
    await other.getByTitle('Next 3 Days').click();
    await world.saved(page);
    const refreshed = page.waitForResponse('**/graphql');
    await add(column(other, TODAY), 'milk');
    await refreshed;
    await world.saved(page);
    const gate = await Gate.on(page, ['todos']);
    await page.getByTitle('Next 3 Days').click();
    await textsBecome(texts(column(page, TODAY)), ['milk']);
    assert.equal(await dayLoading(page).count(), 0);
    for (const days of [1, 7, 5, 3]) {
      await page.locator('.btn-header-view', { hasText: String(days) }).click();
      await page.locator(`.btn-header-view.active`, { hasText: String(days) }).waitFor();
      assert.equal(await dayLoading(page).count(), 0);
    }
    await gate.open();
    await world.saved(page);
    await textsBecome(texts(page), ['milk']);
  },
};

const loadingDays: Scenario = {
  name: 'days still loading do not hide the loaded ones',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/app');
    await add(column(page, TODAY), 'milk');
    await world.saved(page);
    const gate = await Gate.on(page, ['todos']);
    for (let day = 0; day < 6; day += 1) await page.getByTitle('Next Day').click();
    for (let day = 0; day < 5; day += 1) await page.getByTitle('Previous Day').click();
    await textsBecome(texts(column(page, 0)), ['milk']);
    await page.getByTitle('Next 3 Days').click();
    await page.getByTitle('Next 3 Days').click();
    await page.getByTitle('Previous Day').click();
    await textsBecome(dayLoading(column(page, 2)), ['']);
    assert.equal(await dayLoading(page).count(), 1);
    assert.equal(await page.locator('.day-column').count(), 3);
    assert.equal(await page.getByPlaceholder('Add a todo...').count(), 2);
    await gate.open();
    await textsBecome(dayLoading(page), []);
    assert.equal(await page.getByPlaceholder('Add a todo...').count(), 3);
  },
};

const failedPreload: Scenario = {
  name: 'preload that fails shows no error',
  expectedErrors: /net::ERR_FAILED/,
  run: async world => {
    const account = await world.account();
    const page = await world.page();
    await page.addInitScript(
      ({ token, user }) => {
        localStorage.setItem('token', token);
        localStorage.setItem('user', JSON.stringify(user));
      },
      { token: account.token, user: account.user }
    );
    const gate = await Gate.on(page, ['todos']);
    await page.goto('http://localhost:5173/app');
    await gate.holds(1);
    await gate.openHeld();
    await column(page, TODAY).waitFor();
    await gate.holds(1);
    await add(column(page, TODAY), 'milk');
    await gate.fail();
    await item(page, 'milk').waitFor();
    await textsBecome(page.locator('.error-banner'), []);
  },
};

const preloadedList: Scenario = {
  name: 'preloaded list opens at once',
  run: async world => {
    const account = await world.account();
    for (const name of ['Books', 'Films']) {
      const { id } = await edit(account.token, 'createLaterList', { listName: name });
      await edit(account.token, 'createLaterListTodo', { listId: id, text: `${name} item` });
    }
    const page = await world.signedIn(account, '/later');
    await textsBecome(texts(page), ['Books item']);
    await page.locator('.sidebar-list-item', { hasText: 'Films' }).hover();
    await world.saved(page);
    const gate = await Gate.on(page, ['laterListTodos']);
    await page.locator('.sidebar-list-item', { hasText: 'Films' }).click();
    await textsBecome(texts(page), ['Films item']);
    await gate.holds(1);
    await gate.open();
  },
};

const signedOut: Scenario = {
  name: 'signing out clears what the next account sees',
  run: async world => {
    const first = await world.account();
    const second = await world.account();
    await edit(first.token, 'createLaterList', { listName: 'Secret' });
    await edit(first.token, 'createRoutine', { name: 'Secret' });
    const page = await world.signedIn(first, '/app');
    await add(column(page, TODAY), 'secret');
    await item(page, 'secret').waitFor();
    await page.getByRole('button', { name: 'Later' }).click();
    await page.locator('.list-detail-title').waitFor();
    await page.getByTitle('Settings').click();
    await page.getByRole('button', { name: 'Logout' }).click();
    await page.getByRole('link', { name: 'Sign In' }).click();
    await page.fill('#email', second.email);
    await page.fill('#password', second.password);
    const gate = await Gate.on(page, ['todos', 'laterLists', 'routines']);
    await page.getByRole('button', { name: 'Sign In' }).click();
    await dayLoading(page).first().waitFor();
    for (const tab of ['Later', 'Routines']) {
      await page.getByRole('button', { name: tab }).click();
      await page.locator('.sidebar-loading').waitFor();
    }
    await textsBecome(page.getByText(/secret/i), []);
    await gate.open();
    await page.getByRole('button', { name: 'Now' }).click();
    await column(page, TODAY).waitFor();
    await textsBecome(texts(page), []);
  },
};

const countTimers = (page: Page): Promise<unknown> =>
  page.addInitScript(() => {
    const timers = new Set<number>();
    const { setTimeout: start, clearTimeout: stop } = window;
    window.setTimeout = ((work: () => void, delay_ms: number) => {
      const timer = start(() => {
        timers.delete(timer);
        work();
      }, delay_ms);
      timers.add(timer);
      return timer;
    }) as typeof window.setTimeout;
    window.clearTimeout = timer => {
      timers.delete(timer as number);
      stop(timer);
    };
    Object.assign(window, { timersActive: () => timers.size });
  });

const visitEverything = async (page: Page): Promise<void> => {
  await page.getByRole('button', { name: 'Now' }).click();
  await page.getByTitle('Pick a date').click();
  await page.locator('.calendar-picker').waitFor();
  await page.getByTitle('Next Day').click();
  await item(page, 'milk').locator('.todo-text').dblclick();
  await page.locator('.todo-edit-input').press('Escape');
  await page.getByTitle('Previous Day').click();
  await page.getByRole('button', { name: 'Later' }).click();
  await page.getByTitle('New list').click();
  await page.locator('.modal-content .btn-close').click();
  await page.getByRole('button', { name: 'Routines' }).click();
  await page.locator('.routine-name-display').waitFor();
  await page.getByTitle('Toggle analytics').click();
  await page.locator('.btn-sidebar-delete').click();
  await page.getByTitle('Settings').click();
  await page.locator('.timezone-trigger').click();
  await page.getByTitle('Back to Todos').click();
};

const leftBehind: Scenario = {
  name: 'moving between pages leaves nothing behind',
  run: async world => {
    const account = await world.account();
    await edit(account.token, 'createRoutine', { name: 'Morning' });
    const page = await world.signedIn(account, '/app');
    await add(column(page, TODAY), 'milk');
    await countTimers(page);
    await world.reloadWhenSaved(page);
    const session = await page.context().newCDPSession(page);
    const measure = async () => {
      await world.saved(page);
      await session.send('HeapProfiler.collectGarbage');
      const counters = await session.send('Memory.getDOMCounters');
      const timers = await page.evaluate(() =>
        (window as unknown as { timersActive: () => number }).timersActive()
      );
      return { ...counters, timers };
    };
    for (let round = 0; round < 3; round += 1) await visitEverything(page);
    const before = await measure();
    for (let round = 0; round < ROUNDS; round += 1) await visitEverything(page);
    const after = await measure();
    const growth = `${JSON.stringify(before)} became ${JSON.stringify(after)}`;
    assert.ok(after.jsEventListeners - before.jsEventListeners <= LISTENERS_GROWTH_MAX, growth);
    assert.ok(after.nodes - before.nodes <= NODES_GROWTH_MAX, growth);
    assert.ok(after.timers <= before.timers, growth);
  },
};

export const instantScenarios = [
  slowAdds,
  slowRecurring,
  slowMove,
  failedAdd,
  staleRead,
  itemsAndSteps,
  preloadedDays,
  loadingDays,
  failedPreload,
  preloadedList,
  signedOut,
  leftBehind,
];
