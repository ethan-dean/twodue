import { useEffect, useState } from 'react';

const MOBILE_WIDTH_MAX = 768;

export const isMobileWidth = (): boolean => window.innerWidth < MOBILE_WIDTH_MAX;

export const useIsMobile = (): boolean => {
  const [isMobile, setIsMobile] = useState(isMobileWidth);

  useEffect(() => {
    const onResize = (): void => setIsMobile(isMobileWidth());
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  return isMobile;
};
