import {
  format,
  parse,
  isSameDay as dateFnsIsSameDay,
  addDays as dateFnsAddDays,
  parseISO,
  startOfDay,
} from 'date-fns';

export const formatDate = (date: Date | string, formatString: string = 'MMM d, yyyy'): string => {
  const dateObj = typeof date === 'string' ? parseISO(date) : date;
  return format(dateObj, formatString);
};

export const formatDateForAPI = (date: Date): string => {
  return format(date, 'yyyy-MM-dd');
};

export const parseDate = (dateString: string): Date => {
  return parse(dateString, 'yyyy-MM-dd', new Date());
};

export const parseDateISO = (dateString: string): Date => {
  return parseISO(dateString);
};

export const isSameDay = (date1: Date | string, date2: Date | string): boolean => {
  const d1 = typeof date1 === 'string' ? parseISO(date1) : date1;
  const d2 = typeof date2 === 'string' ? parseISO(date2) : date2;
  return dateFnsIsSameDay(d1, d2);
};

export const addDays = (date: Date | string, days: number): Date => {
  const dateObj = typeof date === 'string' ? parseISO(date) : date;
  return dateFnsAddDays(dateObj, days);
};

export const getCurrentDate = (): Date => {
  return startOfDay(new Date());
};

export const getDateRange = (centerDate: Date, numDays: 1 | 3 | 5 | 7): Date[] => {
  const dates: Date[] = [];
  const halfDays = Math.floor(numDays / 2);

  for (let i = -halfDays; i <= halfDays; i++) {
    dates.push(addDays(centerDate, i));
  }

  return dates;
};

export const getDayOfWeek = (date: Date | string): string => {
  const dateObj = typeof date === 'string' ? parseISO(date) : date;
  return format(dateObj, 'EEEE');
};

export const getShortDayOfWeek = (date: Date | string): string => {
  const dateObj = typeof date === 'string' ? parseISO(date) : date;
  return format(dateObj, 'EEE');
};

export const isToday = (date: Date | string): boolean => {
  return isSameDay(date, new Date());
};

export const isPast = (date: Date | string): boolean => {
  const dateObj = typeof date === 'string' ? parseISO(date) : date;
  return startOfDay(dateObj) < startOfDay(new Date());
};

export const isFuture = (date: Date | string): boolean => {
  const dateObj = typeof date === 'string' ? parseISO(date) : date;
  return startOfDay(dateObj) > startOfDay(new Date());
};
