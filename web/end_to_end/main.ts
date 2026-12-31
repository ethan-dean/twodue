import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { existsSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import { chromium, type Browser } from 'playwright-core';
import { WEB_URL, World, type Scenario } from './harness.ts';
import { accountScenarios } from './scenarios/account.ts';
import { draggingScenarios } from './scenarios/dragging.ts';
import { instantScenarios } from './scenarios/instant.ts';
import { listScenarios } from './scenarios/lists.ts';
import { mobileScenarios } from './scenarios/mobile.ts';
import { navigationScenarios } from './scenarios/navigation.ts';
import { recurringScenarios } from './scenarios/recurring.ts';
import { routineScenarios } from './scenarios/routines.ts';
import { todoScenarios } from './scenarios/todos.ts';
import { typingScenarios } from './scenarios/typing.ts';
import { versionScenarios } from './scenarios/versions.ts';

const ROOT = path.resolve(import.meta.dirname, '../..');
const SCREENSHOTS = path.join(ROOT, '.local/web_failures');
const WORKBENCH = path.join(ROOT, 'target/release/workbench');
const VITE = [path.join(ROOT, 'web/node_modules/.bin/vite'), 'preview', path.join(ROOT, 'web')];
const PARALLEL_MAX = 3;
const SCENARIO_TIMEOUT_MS = 60_000;
const SERVER_ATTEMPTS_MAX = 100;
const SERVER_DELAY_MS = 100;

const scenarios: Scenario[] = [
  ...accountScenarios,
  ...todoScenarios,
  ...recurringScenarios,
  ...listScenarios,
  ...routineScenarios,
  ...mobileScenarios,
  ...typingScenarios,
  ...navigationScenarios,
  ...draggingScenarios,
  ...instantScenarios,
  ...versionScenarios,
];

const findBrowser = (): string => {
  if (process.env.CHROMIUM) return process.env.CHROMIUM;
  const directories = (process.env.PATH ?? '').split(':');
  const found = directories.map(entry => path.join(entry, 'chromium')).find(existsSync);
  if (!found) throw new Error('chromium is not on the path and CHROMIUM is not set');
  return found;
};

const isServing = async (): Promise<boolean> => {
  const response = await fetch(WEB_URL).catch(() => null);
  return response !== null && response.ok;
};

const startServer = async (command: string[]): Promise<ChildProcess> => {
  if (await isServing()) throw new Error(`stop what is running on ${WEB_URL} first`);
  const server = spawn(command[0], command.slice(1), {
    cwd: ROOT,
    stdio: ['ignore', 'ignore', 'inherit'],
  });
  for (let attempt = 0; attempt < SERVER_ATTEMPTS_MAX; attempt += 1) {
    await new Promise(resolve => setTimeout(resolve, SERVER_DELAY_MS));
    if (server.exitCode !== null) throw new Error(`${command[0]} stopped`);
    if (await isServing()) return server;
  }
  server.kill();
  throw new Error(`${command[0]} did not start`);
};

const unexpectedErrorsPure = (errors: string[], expected?: RegExp): string[] =>
  errors.filter(error => !expected?.test(error));

const timeout = (): Promise<never> =>
  new Promise((_, reject) => {
    const timer = setTimeout(() => reject(new Error('timed out')), SCENARIO_TIMEOUT_MS);
    timer.unref();
  });

const passes = async (browser: Browser, scenario: Scenario, index: number): Promise<boolean> => {
  const world = new World(browser, index);
  const started = Date.now();
  try {
    await Promise.race([scenario.run(world), timeout()]);
    const errors = unexpectedErrorsPure(world.errors, scenario.expectedErrors);
    if (errors.length > 0) throw new Error(`browser errors: ${errors.join('\n')}`);
    console.log(`passed ${scenario.name} in ${((Date.now() - started) / 1000).toFixed(1)} s`);
    return true;
  } catch (error) {
    console.log(`FAILED ${scenario.name}: ${(error as Error).message}`);
    if (world.errors.length > 0) console.log(world.errors.join('\n'));
    mkdirSync(SCREENSHOTS, { recursive: true });
    for (const [number, page] of world.pages.entries()) {
      const file = `${scenario.name.replaceAll(' ', '_')}_${number}.png`;
      await page.screenshot({ path: path.join(SCREENSHOTS, file) }).catch(() => undefined);
    }
    return false;
  } finally {
    await world.close();
  }
};

const runAll = async (filter: string): Promise<boolean> => {
  const selected = scenarios.filter(scenario => scenario.name.includes(filter));
  if (selected.length === 0) throw new Error(`no scenario contains ${filter}`);
  const browser = await chromium.launch({
    executablePath: findBrowser(),
    args: ['--no-sandbox', '--disable-dev-shm-usage'],
  });
  const queue = [...selected.entries()];
  let failures = 0;
  const worker = async (): Promise<void> => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      if (!(await passes(browser, next[1], next[0]))) failures += 1;
    }
  };
  await Promise.all(Array.from({ length: PARALLEL_MAX }, worker));
  await browser.close();
  console.log(`${selected.length - failures} of ${selected.length} web scenarios passed`);
  return failures === 0;
};

const workbench = (action: string): boolean =>
  spawnSync(WORKBENCH, [action], { stdio: 'inherit' }).status === 0;

const main = async (): Promise<boolean> => {
  const separator = process.argv.indexOf('--serve');
  const command = separator === -1 ? VITE : process.argv.slice(separator + 1);
  const filter = separator === 2 ? '' : (process.argv[2] ?? '');
  if (!workbench('up')) return false;
  try {
    const server = await startServer(command);
    try {
      return await runAll(filter);
    } finally {
      server.kill();
    }
  } finally {
    workbench('down');
  }
};

process.exitCode = (await main()) ? 0 : 1;
