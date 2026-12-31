const MOBILE_WIDTH_MAX = 768;

export const isMobileWidth = (): boolean => window.innerWidth < MOBILE_WIDTH_MAX;
