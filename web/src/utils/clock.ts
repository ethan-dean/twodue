import { State } from '../core/state';
import { today, type Day } from './days';

const CHECK_MS = 60_000;

const day = new State<Day>(today());

export const currentDay = (): Day => day.read();

export const startClock = (): void => {
  const check = (): void => day.write(today());
  window.setInterval(check, CHECK_MS);
  document.addEventListener('visibilitychange', check);
};
