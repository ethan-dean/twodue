import { useState } from 'react';
import type { ViewMode } from '../types';
import { currentDate } from '../utils/dateUtils';
import { isMobileWidth } from './useIsMobile';

const VIEW_MODE_KEY = 'todue_view_mode';
export const VIEW_MODES: readonly ViewMode[] = [1, 3, 5, 7];

const viewModePure = (saved: string | null, isMobile: boolean): ViewMode =>
  VIEW_MODES.find(mode => String(mode) === saved) ?? (isMobile ? 1 : 3);

export const useTodoView = () => {
  const [selectedDate, changeDate] = useState<Date>(currentDate);
  const [viewMode, setMode] = useState<ViewMode>(() =>
    viewModePure(localStorage.getItem(VIEW_MODE_KEY), isMobileWidth())
  );

  const setViewMode = (mode: ViewMode): void => {
    setMode(mode);
    localStorage.setItem(VIEW_MODE_KEY, String(mode));
  };

  return { selectedDate, changeDate, viewMode, setViewMode };
};
