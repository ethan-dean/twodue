import { element, type Attributes, type Child } from './element';
import { flush, State } from './state';

const location = new State(window.location.pathname + window.location.search);

const isPlainClickPure = (event: MouseEvent): boolean =>
  event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey;

export const startRouter = (): void => {
  window.addEventListener('popstate', () => {
    location.write(window.location.pathname + window.location.search);
    flush();
  });
};

export const path = (): string => location.read().split('?')[0];

export const searchParameter = (name: string): string | null =>
  new URLSearchParams(location.read().split('?')[1] ?? '').get(name);

export const navigate = (target: string, isReplacing = false): void => {
  const isSame = target === window.location.pathname + window.location.search;
  if (isSame || isReplacing) window.history.replaceState(null, '', target);
  else window.history.pushState(null, '', target);
  location.write(target);
};

export const link = (target: string, attributes: Attributes, ...children: Child[]): HTMLElement => {
  const click = (event: MouseEvent): void => {
    if (!isPlainClickPure(event)) return;
    event.preventDefault();
    navigate(target);
  };
  return element('a', { ...attributes, href: target, on: { click } }, ...children);
};
