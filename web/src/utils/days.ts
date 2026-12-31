import { assert } from '../core/assert';
import type { ViewMode } from '../types';

export type Day = string;

export const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

const DAY_MS = 86_400_000;
const DAYS_IN_WEEK = 7;
const WEEKDAY_OF_FIRST_DAY = 4;

interface DayParts {
  year: number;
  month: number;
  date: number;
}

const partsPure = (day: Day): DayParts => {
  const [year, month, date] = day.split('-').map(Number);
  assert(month >= 1 && month <= 12, `${day} has a month`);
  assert(date >= 1 && date <= 31, `${day} has a date`);
  return { year, month, date };
};

const numberPure = (day: Day): number => {
  const { year, month, date } = partsPure(day);
  return Date.UTC(year, month - 1, date) / DAY_MS;
};

const fromNumberPure = (number: number): Day =>
  new Date(number * DAY_MS).toISOString().slice(0, 'YYYY-MM-DD'.length);

const dayPure = (year: number, month: number, date: number): Day =>
  fromNumberPure(Date.UTC(year, month - 1, date) / DAY_MS);

export const addDaysPure = (day: Day, count: number): Day =>
  fromNumberPure(numberPure(day) + count);

export const daysBetweenPure = (first: Day, last: Day): number =>
  numberPure(last) - numberPure(first);

export const rangePure = (first: Day, last: Day): Day[] => {
  assert(first <= last, 'a range runs forwards');
  const length = daysBetweenPure(first, last) + 1;
  return Array.from({ length }, (_, index) => addDaysPure(first, index));
};

export const startOfMonthPure = (day: Day): Day => `${day.slice(0, 'YYYY-MM'.length)}-01`;

export const endOfMonthPure = (day: Day): Day => {
  const { year, month } = partsPure(day);
  return dayPure(year, month + 1, 0);
};

export const addMonthsPure = (day: Day, count: number): Day => {
  const { year, month, date } = partsPure(day);
  const last = endOfMonthPure(dayPure(year, month + count, 1));
  return dayPure(year, month + count, Math.min(date, partsPure(last).date));
};

export const weekdayPure = (day: Day): number =>
  (((numberPure(day) + WEEKDAY_OF_FIRST_DAY) % DAYS_IN_WEEK) + DAYS_IN_WEEK) % DAYS_IN_WEEK;

export const isSameMonthPure = (first: Day, second: Day): boolean =>
  startOfMonthPure(first) === startOfMonthPure(second);

export const dateNumberPure = (day: Day): number => partsPure(day).date;

export const monthDaysPure = (month: Day): Day[] =>
  rangePure(startOfMonthPure(month), endOfMonthPure(month));

export const calendarDaysPure = (month: Day): Day[] => {
  const first = startOfMonthPure(month);
  const last = endOfMonthPure(month);
  return rangePure(
    addDaysPure(first, -weekdayPure(first)),
    addDaysPure(last, DAYS_IN_WEEK - 1 - weekdayPure(last))
  );
};

export const viewDaysPure = (center: Day, mode: ViewMode): Day[] => {
  const first = addDaysPure(center, -Math.floor(mode / 2));
  return rangePure(first, addDaysPure(first, mode - 1));
};

export const weekdayNamePure = (day: Day): string => WEEKDAYS[weekdayPure(day)];

export const dayNamePure = (day: Day): string => {
  const { month, date } = partsPure(day);
  return `${weekdayNamePure(day)}, ${MONTHS[month - 1].slice(0, 3)} ${date}`;
};

export const monthNamePure = (day: Day): string => {
  const { year, month } = partsPure(day);
  return `${MONTHS[month - 1]} ${year}`;
};

export const timeNamePure = (time: string): string => {
  const [hour, minute] = time.split(':');
  const half = Number(hour) < 12 ? 'AM' : 'PM';
  return `${Number(hour) % 12 || 12}:${minute} ${half}`;
};

export const today = (): Day => {
  const now = new Date();
  return dayPure(now.getFullYear(), now.getMonth() + 1, now.getDate());
};
