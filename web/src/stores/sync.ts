import { State } from '../core/state';

const SHOWN_MS = 500;

const shown = new State(false);
let timer: number | undefined;

export const isSyncShown = (): boolean => shown.read();

export const showSync = (): void => {
  window.clearTimeout(timer);
  shown.write(true);
  timer = window.setTimeout(() => shown.write(false), SHOWN_MS);
};
