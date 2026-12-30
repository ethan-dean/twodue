import { textsBecome, type Scenario } from '../harness.ts';
import { add, column, item, texts, TODAY, TOMORROW } from './todos.ts';

const creation: Scenario = {
  name: 'recurring todos appear on later days at once',
  run: async world => {
    const account = await world.account();
    const first = await world.signedIn(account, '/app');
    const second = await world.signedIn(account, '/app');
    await add(column(first, TODAY), 'stretch every day');
    for (const page of [first, second]) {
      await textsBecome(texts(column(page, TODAY)), ['stretch']);
      await textsBecome(texts(column(page, TOMORROW)), ['stretch']);
    }
    await first.getByTitle('Next 3 Days').click();
    await textsBecome(texts(first), ['stretch', 'stretch', 'stretch']);
  },
};

const phrase: Scenario = {
  name: 'recurring phrase added by editing a todo',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    await add(column(page, TODAY), 'walk');
    await item(page, 'walk').locator('.todo-text').dblclick();
    await page.locator('.todo-edit-input').fill('walk every day');
    await page.locator('.todo-edit-input').press('Enter');
    await textsBecome(texts(column(page, TODAY)), ['walk']);
    await textsBecome(texts(column(page, TOMORROW)), ['walk']);
  },
};

const completion: Scenario = {
  name: 'recurring instance completes and uncompletes',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/app');
    await add(column(page, TODAY), 'stretch every day');
    const instance = item(column(page, TOMORROW), 'stretch');
    await instance.locator('input[type=checkbox]').click();
    await column(page, TOMORROW).locator('.todo-item.completed').waitFor();
    await column(page, TOMORROW).locator('.todo-item:not(.virtual).completed').waitFor();
    await instance.locator('input[type=checkbox]').click();
    await column(page, TOMORROW).locator('.todo-item:not(.completed)').first().waitFor();
    await world.reloadWhenSaved(page);
    await column(page, TODAY).locator('.todo-item', { hasText: 'stretch' }).waitFor();
    await textsBecome(column(page, TOMORROW).locator('.todo-item.completed'), []);
  },
};

const deletion: Scenario = {
  name: 'recurring delete one or all future',
  run: async world => {
    const account = await world.account();
    const first = await world.signedIn(account, '/app');
    const second = await world.signedIn(account, '/app');
    await add(column(first, TODAY), 'stretch every day');
    await textsBecome(texts(second), ['stretch', 'stretch']);
    first.once('dialog', dialog => dialog.dismiss());
    await item(column(first, TOMORROW), 'stretch').getByTitle('Delete').click();
    for (const page of [first, second]) await textsBecome(texts(page), ['stretch']);
    await first.getByTitle('Next Day').click();
    await textsBecome(texts(column(first, 2)), ['stretch']);
    await second.getByTitle('Next Day').click();
    await textsBecome(texts(column(second, 2)), ['stretch']);
    first.once('dialog', dialog => dialog.accept());
    await item(column(first, 2), 'stretch').getByTitle('Delete').click();
    for (const page of [first, second]) {
      await textsBecome(texts(column(page, 2)), []);
      await textsBecome(texts(column(page, 0)), ['stretch']);
    }
  },
};

export const recurringScenarios = [creation, phrase, completion, deletion];
