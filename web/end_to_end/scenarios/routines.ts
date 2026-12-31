import assert from 'node:assert/strict';
import type { Page } from 'playwright-core';
import { drag, textsBecome, type Account, type Scenario, type World } from '../harness.ts';

const createRoutine = async (page: Page, name: string, steps: string[]): Promise<void> => {
  await page.getByTitle('New routine').click();
  await page.getByPlaceholder('e.g., Morning Routine').fill(name);
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  await page.locator('.routine-name-display', { hasText: name }).waitFor();
  for (const step of steps) {
    await page.getByPlaceholder('Add a step...').fill(step);
    await page.getByPlaceholder('Add a step...').press('Enter');
    await page.locator('.routine-step-item', { hasText: step }).waitFor();
  }
};

const steps = (page: Page) => page.locator('.routine-step-item .step-text');

const editing: Scenario = {
  name: 'routines edit steps and names live',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/routines');
    await createRoutine(page, 'Morning', ['shower', 'coffee', 'shave']);
    const other = await world.signedIn(account, '/routines');
    const row = (text: string) => page.locator('.routine-step-item', { hasText: text });
    await drag(page, row('shower').locator('.step-drag-handle'), row('shave'));
    await textsBecome(steps(page), ['coffee', 'shave', 'shower']);
    await textsBecome(steps(other), ['coffee', 'shave', 'shower']);
    await steps(page).nth(0).click();
    await page.locator('.step-edit input').fill('tea');
    await page.locator('.step-edit input').press('Enter');
    await page.locator('.step-notes-display').nth(0).click();
    await page.getByPlaceholder('Add notes...').fill('green');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await textsBecome(steps(other), ['tea', 'shave', 'shower']);
    await other.locator('.step-notes', { hasText: 'green' }).waitFor();
    await page.getByTitle('Delete step').nth(1).click();
    await page.getByTitle('Click again to confirm').click();
    await textsBecome(steps(other), ['tea', 'shower']);
    await page.locator('.routine-name-display').click();
    await page.locator('.routine-name-edit input').fill('Dawn');
    await page.locator('.routine-name-edit input').press('Enter');
    await textsBecome(other.locator('.sidebar-routine-name'), ['Dawn']);
    await page.locator('.sidebar-routine-item').getByTitle('Delete').click();
    await page.locator('.sidebar-routine-item').getByTitle('Click again to confirm').click();
    await other.getByText('Create a routine to get started').waitFor();
  },
};

const execution: Scenario = {
  name: 'routines run finish abandon and analytics',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/routines');
    await createRoutine(page, 'Morning', ['shower', 'coffee']);
    await page.getByRole('button', { name: 'Start' }).click();
    await page.waitForURL('**/execute');
    await page.locator('.notes-display-section').click();
    await page.getByPlaceholder('Add notes for this step...').fill('cold');
    await page.getByRole('button', { name: 'Save' }).click();
    await page.locator('.current-step-notes', { hasText: 'cold' }).waitFor();
    await page.locator('.btn-complete').click();
    await page.locator('.current-step-text', { hasText: 'coffee' }).waitFor();
    await world.reloadWhenSaved(page);
    await page.getByText('1 of 2 steps').waitFor();
    await page.locator('.btn-skip').click();
    await page.getByText('1 completed, 1 skipped').waitFor();
    await page.locator('.btn-finish').click();
    await page.waitForURL(/routines\/\d+$/);
    await page.getByTitle('Toggle analytics').click();
    await page.locator('.calendar-days .calendar-day.completed .day-indicator').waitFor();
    const names = await page.locator('.analytics-calendar .calendar-weekdays').boundingBox();
    const days = await page.locator('.analytics-calendar .calendar-days').boundingBox();
    assert.ok(names && days, 'the calendar is visible');
    assert.ok(names.y + names.height <= days.y, 'the names are above the days');
    assert.deepEqual([names.x, names.width], [days.x, days.width]);
    await textsBecome(page.locator('.summary-value'), ['1', '0']);
    await textsBecome(page.locator('.step-rate'), ['100%', '0%']);
    await page.getByRole('button', { name: 'Start' }).click();
    await page.waitForURL('**/execute');
    await page.getByTitle('Abandon routine').click();
    await page.waitForURL(/routines\/\d+$/);
    await page.getByRole('button', { name: 'Start' }).waitFor();
  },
};

const prompted = async (world: World, account: Account): Promise<Page> => {
  const page = await world.signedIn(account, '/routines');
  await page.locator('.prompt-item').first().waitFor();
  return page;
};

const prompts: Scenario = {
  name: 'routines schedule and prompts',
  run: async world => {
    const account = await world.account();
    const page = await world.signedIn(account, '/routines');
    for (const name of ['Evening', 'Morning', 'Night']) {
      await createRoutine(page, name, ['one', 'two']);
      await page.getByRole('button', { name: 'Edit Schedule' }).click();
      for (const day of await page.locator('.schedule-day-toggle').all()) await day.click();
      await page.locator('.schedule-time-input').first().fill('07:30');
      await page.getByRole('button', { name: 'Save Schedule' }).click();
      await page.locator('.schedule-summary', { hasText: 'Every day' }).waitFor();
    }
    const other = await prompted(world, account);
    const names = other.locator('.prompt-item h3');
    await textsBecome(names, ['Evening', 'Morning', 'Night']);
    await other.locator('.prompt-item').nth(0).getByRole('button', { name: 'Later' }).click();
    await textsBecome(names, ['Morning', 'Night']);
    await other.locator('.btn-done-dropdown').nth(0).click();
    await other.getByRole('button', { name: 'Partially Done' }).click();
    const boxes = other.locator('.partial-step-item input');
    await boxes.nth(1).uncheck();
    await other.getByRole('button', { name: 'Mark Done' }).click();
    await textsBecome(names, ['Night']);
    await other.getByRole('button', { name: 'Already Done' }).click();
    await other.locator('.prompt-item').waitFor({ state: 'detached' });
    await world.reloadWhenSaved(other);
    await other.locator('.sidebar-routine-item').first().waitFor();
    assert.equal(await other.locator('.prompt-item').count(), 0);
  },
};

const notes: Scenario = {
  name: 'routines notes keep their lines and stay inside the step',
  run: async world => {
    const page = await world.signedIn(await world.account(), '/routines');
    await createRoutine(page, 'Morning', ['shower', 'coffee']);
    const text = `first\nsecond\n${'unbroken'.repeat(40)}`;
    await page.locator('.step-notes-display').first().click();
    await page.getByPlaceholder('Add notes...').fill(text);
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await textsBecome(page.locator('.step-notes'), [text, 'Add notes...']);
    const content = await page.locator('.step-content').first().boundingBox();
    const shown = await page.locator('.step-notes-display').first().boundingBox();
    assert.ok(content && shown, 'the notes are visible');
    assert.deepEqual([shown.x, shown.width], [content.x, content.width]);
    const handle = await page.locator('.step-drag-handle').nth(1).boundingBox();
    assert.ok(handle, 'the handle is visible');
    await page.mouse.move(handle.x + 5, handle.y + 5);
    await page.mouse.down();
    await page.mouse.move(handle.x + 5, handle.y + 30, { steps: 4 });
    await textsBecome(page.locator('.drag-preview .step-notes'), ['Add notes...']);
    await page.keyboard.press('Escape');
    await page.mouse.up();
    await page.locator('.drag-preview').waitFor({ state: 'detached' });
    await page.getByRole('button', { name: 'Start' }).click();
    await textsBecome(page.locator('.current-step-notes'), [text]);
  },
};

export const routineScenarios = [editing, notes, execution, prompts];
