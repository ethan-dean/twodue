import {
  addDays,
  eachDayOfInterval,
  endOfMonth,
  endOfWeek,
  format,
  isSameDay,
  parse,
  startOfDay,
  startOfMonth,
  startOfWeek,
} from 'date-fns';
import type { ViewMode } from '../types';

export const formatDatePure = (date: Date, pattern: string): string => format(date, pattern);

export const formatDateForApiPure = (date: Date): string => format(date, 'yyyy-MM-dd');

export const parseDatePure = (text: string): Date => parse(text, 'yyyy-MM-dd', new Date(0));

export const dateRangePure = (center: Date, days: ViewMode): Date[] => {
  const before = Math.floor(days / 2);
  return Array.from({ length: days }, (_, index) => addDays(center, index - before));
};

export const calendarDaysPure = (month: Date): Date[] =>
  eachDayOfInterval({
    start: startOfWeek(startOfMonth(month)),
    end: endOfWeek(endOfMonth(month)),
  });

export const currentDate = (): Date => startOfDay(new Date());

export const isToday = (date: Date): boolean => isSameDay(date, new Date());

export const parseTimePure = (time: string): Date => parse(time.slice(0, 5), 'HH:mm', new Date(0));
