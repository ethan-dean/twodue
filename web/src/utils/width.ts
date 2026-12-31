import { listen } from '../core/events';
import { State } from '../core/state';

const MOBILE_WIDTH_MAX = 768;

export const isMobileWidth = (): boolean => window.innerWidth < MOBILE_WIDTH_MAX;

export const mobileWidth = (): (() => boolean) => {
  const isMobile = new State(isMobileWidth());
  listen(window, 'resize', () => isMobile.write(isMobileWidth()));
  return () => isMobile.read();
};
