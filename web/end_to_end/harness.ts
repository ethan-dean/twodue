import assert from 'node:assert/strict';
import type { Browser, BrowserContextOptions, Locator, Page, Route } from 'playwright-core';
import operationIds from '../src/services/operations.json' with { type: 'json' };

export const WEB_URL = 'http://localhost:5173';
const GRAPHQL_URL = 'http://127.0.0.1:4114/graphql';
const MAILBOX_URL = 'http://127.0.0.1:4112/emails?to=';
const ACTION_TIMEOUT_MS = 10_000;
const EMAIL_ATTEMPTS_MAX = 50;
const EMAIL_DELAY_MS = 200;
const SETTLED_MS = 200;
export const SYNC_ICON_ERROR = 'the sync icon was shown';
const PASSWORD = 'Passw0rd!';
const DESKTOP = { width: 1300, height: 900 };

export interface Account {
  email: string;
  password: string;
  token: string;
  user: unknown;
}

interface Traffic {
  inFlight: number;
  changedAt: number;
}

export interface Scenario {
  name: string;
  expectedErrors?: RegExp;
  run: (world: World) => Promise<void>;
}

const reportSyncIcon = (message: string): void => {
  const isIcon = (node: Node): boolean =>
    node instanceof Element && node.classList.contains('sync-icon');
  new MutationObserver(changes => {
    if (changes.some(change => [...change.addedNodes].some(isIcon))) console.error(message);
  }).observe(document, { childList: true, subtree: true });
};

export const delay = (duration_ms: number): Promise<void> =>
  new Promise(resolve => setTimeout(resolve, duration_ms));

const linkPure = (html: string, path: string): string | undefined =>
  html.match(new RegExp(`${WEB_URL}/${path}\\?token=[0-9A-Za-z_-]+`))?.[0];

export const emailedLink = async (email: string, path: string): Promise<string> => {
  for (let attempt = 0; attempt < EMAIL_ATTEMPTS_MAX; attempt += 1) {
    const response = await fetch(MAILBOX_URL + encodeURIComponent(email));
    const emails: { html: string }[] = await response.json();
    const links = emails.map(message => linkPure(message.html, path)).filter(Boolean);
    if (links.length > 0) return links[links.length - 1]!;
    await delay(EMAIL_DELAY_MS);
  }
  throw new Error(`no email with a ${path} link arrived`);
};

export class World {
  readonly errors: string[] = [];
  readonly pages: Page[] = [];
  private readonly traffic = new Map<Page, Traffic>();
  private readonly browser: Browser;
  private readonly index: number;
  private accounts = 0;

  constructor(browser: Browser, index: number) {
    this.browser = browser;
    this.index = index;
  }

  newEmail(): string {
    this.accounts += 1;
    return `web-${this.index}-${this.accounts}@example.com`;
  }

  async page(options: BrowserContextOptions = {}): Promise<Page> {
    const context = await this.browser.newContext({ viewport: DESKTOP, ...options });
    const page = await context.newPage();
    page.setDefaultTimeout(ACTION_TIMEOUT_MS);
    page.on('pageerror', error => this.errors.push(`crash: ${error.message}`));
    page.on('console', message => {
      if (message.type() === 'error') this.errors.push(message.text());
    });
    await page.addInitScript(reportSyncIcon, SYNC_ICON_ERROR);
    this.pages.push(page);
    this.watchTraffic(page);
    return page;
  }

  private watchTraffic(page: Page): void {
    const traffic: Traffic = { inFlight: 0, changedAt: Date.now() };
    const count = (difference: number) => (): void => {
      traffic.inFlight += difference;
      traffic.changedAt = Date.now();
    };
    page.on('request', count(1));
    page.on('requestfinished', count(-1));
    page.on('requestfailed', count(-1));
    this.traffic.set(page, traffic);
  }

  async saved(page: Page): Promise<void> {
    const traffic = this.traffic.get(page)!;
    const deadline = Date.now() + ACTION_TIMEOUT_MS;
    while (traffic.inFlight > 0 || Date.now() - traffic.changedAt < SETTLED_MS) {
      assert.ok(Date.now() < deadline, 'the page keeps sending requests');
      await delay(20);
    }
  }

  async reloadWhenSaved(page: Page): Promise<void> {
    await this.saved(page);
    await page.reload();
  }

  async account(): Promise<Account> {
    const email = this.newEmail();
    const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
    await request(
      `mutation ($email: String!, $password: String!, $timezone: String) {
        register(email: $email, password: $password, timezone: $timezone) { message }
      }`,
      { email, password: PASSWORD, timezone }
    );
    const token = new URL(await emailedLink(email, 'verify-email')).searchParams.get('token');
    await request(`mutation ($token: String!) { verifyEmail(token: $token) { message } }`, {
      token,
    });
    const { login } = await request<{ login: { token: string; user: unknown } }>(
      `mutation ($email: String!, $password: String!) {
        login(email: $email, password: $password) { token user { id email timezone } }
      }`,
      { email, password: PASSWORD }
    );
    return { email, password: PASSWORD, ...login };
  }

  async signedIn(
    account: Account,
    path: string,
    options: BrowserContextOptions = {}
  ): Promise<Page> {
    const page = await this.page(options);
    await page.context().addInitScript(
      ({ token, user }) => {
        if (sessionStorage.getItem('seeded')) return;
        sessionStorage.setItem('seeded', 'true');
        localStorage.setItem('token', token);
        localStorage.setItem('user', JSON.stringify(user));
      },
      { token: account.token, user: account.user }
    );
    const subscribed = eventsReady(page);
    await page.goto(WEB_URL + path);
    await subscribed;
    return page;
  }

  async close(): Promise<void> {
    for (const page of this.pages) await page.context().close();
  }
}

const eventsReady = (page: Page): Promise<void> =>
  new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('no live events')), ACTION_TIMEOUT_MS);
    page.on('websocket', socket => {
      let subscriptions = 0;
      socket.on('framesent', frame => {
        if (String(frame.payload).includes('"subscribe"')) subscriptions += 1;
        if (subscriptions < 3) return;
        clearTimeout(timer);
        setTimeout(resolve, 500);
      });
    });
  });

export const request = async <T>(
  query: string,
  variables: Record<string, unknown>,
  token?: string
): Promise<T> => {
  const response = await fetch(GRAPHQL_URL, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify({ query, variables }),
  });
  const result = await response.json();
  assert.equal(result.errors, undefined, JSON.stringify(result.errors));
  return result.data;
};

const versionQueryPure = (mutation: string): string => {
  if (mutation.includes('LaterList')) return '{ area: laterLists { version } }';
  if (mutation.includes('Routine')) return '{ area: routines { version } }';
  return '{ area: todos(startDate: "2000-01-01", endDate: "2000-01-01") { version } }';
};

export const edit = async (
  token: string,
  mutation: string,
  values: Record<string, string | number | boolean>,
  selection = 'id'
): Promise<{ id: number }> => {
  const { area } = await request<{ area: { version: number } }>(
    versionQueryPure(mutation),
    {},
    token
  );
  const named = Object.entries({ version: area.version + 1, ...values });
  const list = named.map(([name, value]) => `${name}: ${JSON.stringify(value)}`).join(', ');
  const query = `mutation { result: ${mutation}(${list}) { ${selection} } }`;
  return (await request<{ result: { id: number } }>(query, {}, token)).result;
};

export const textsBecome = async (locator: Locator, expected: string[]): Promise<void> => {
  const deadline = Date.now() + ACTION_TIMEOUT_MS;
  let texts: string[] = [];
  while (Date.now() < deadline) {
    texts = (await locator.allInnerTexts()).map(text => text.trim());
    if (JSON.stringify(texts) === JSON.stringify(expected)) return;
    await delay(50);
  }
  assert.deepEqual(texts, expected);
};

export const drag = async (page: Page, from: Locator, to: Locator): Promise<void> => {
  const start = await from.boundingBox();
  const end = await to.boundingBox();
  assert.ok(start && end, 'both ends of a drag are visible');
  await page.mouse.move(start.x + start.width / 2, start.y + start.height / 2);
  await page.mouse.down();
  await page.mouse.move(start.x + start.width / 2, start.y + start.height / 2 + 12, { steps: 4 });
  await page.mouse.move(end.x + end.width / 2, end.y + end.height / 2, { steps: 12 });
  await delay(150);
  await page.mouse.up();
  await page.locator('.drag-preview').waitFor({ state: 'detached' });
};

export const emptied = async (input: Locator): Promise<void> => {
  const deadline = Date.now() + ACTION_TIMEOUT_MS;
  while (Date.now() < deadline) {
    if ((await input.inputValue()) === '' && (await input.isEnabled())) return;
    await delay(20);
  }
  throw new Error('the input was not emptied');
};

export type Operation = keyof typeof operationIds;

export class Gate {
  private readonly held: Route[] = [];
  private isOpen = false;

  static async on(page: Page, operations: Operation[]): Promise<Gate> {
    const gate = new Gate();
    const ids = operations.map(operation => operationIds[operation]);
    await page.route('**/graphql', async route => {
      const { id } = route.request().postDataJSON().extensions;
      if (gate.isOpen || !ids.includes(id)) await route.continue();
      else gate.held.push(route);
    });
    return gate;
  }

  async holds(count: number): Promise<void> {
    const deadline = Date.now() + ACTION_TIMEOUT_MS;
    while (this.held.length < count) {
      assert.ok(Date.now() < deadline, `${count} requests are held`);
      await delay(20);
    }
    assert.equal(this.held.length, count);
  }

  async open(): Promise<void> {
    this.isOpen = true;
    await this.openHeld();
  }

  async openHeld(): Promise<void> {
    for (const route of this.held.splice(0)) await route.continue();
  }

  async fail(): Promise<void> {
    for (const route of this.held.splice(0)) await route.abort();
  }
}
