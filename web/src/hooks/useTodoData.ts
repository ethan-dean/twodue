import { useCallback, useEffect, useState } from 'react';
import { todoApi } from '../services/todoApi';
import { EventType, type EventMessage, type ViewMode } from '../types';
import { dateRangePure, formatDateForApiPure } from '../utils/dateUtils';
import { fetchedPure, type Todos } from '../utils/todoState';
import { useEvents } from './useEvents';
import { useStore } from './useStore';

const EVENT_TYPES = [EventType.TODOS_CHANGED, EventType.RECURRING_CHANGED];

export const useTodoData = (isAuthenticated: boolean, selectedDate: Date, viewMode: ViewMode) => {
  const [todos, setTodos] = useState<Todos>(new Map());
  const { error, isLoading, read, load, mutate } = useStore();

  const readDates = useCallback(
    (key: string, dates: string[]): Promise<void> =>
      read(
        key,
        () => todoApi.getTodosForDateRange(dates[0], dates[dates.length - 1]),
        fetched => setTodos(previous => fetchedPure(previous, dates, fetched))
      ),
    [read]
  );

  const readView = useCallback(
    (): Promise<void> =>
      readDates('view', dateRangePure(selectedDate, viewMode).map(formatDateForApiPure)),
    [readDates, selectedDate, viewMode]
  );

  const onEvent = useCallback(
    ({ type, data }: EventMessage): void => {
      const visible = dateRangePure(selectedDate, viewMode).map(formatDateForApiPure);
      if (type === EventType.RECURRING_CHANGED) void readView();
      else if (data.date && visible.includes(data.date)) void readDates(data.date, [data.date]);
    },
    [selectedDate, viewMode, readDates, readView]
  );

  useEffect(() => {
    if (isAuthenticated) void load(readView);
  }, [isAuthenticated, load, readView]);
  useEvents(isAuthenticated, EVENT_TYPES, onEvent);

  const mutateTodos = (action: () => Promise<void>): Promise<void> => mutate(action, readView);

  return { todos, setTodos, error, isLoading, mutateTodos };
};

export type TodoData = ReturnType<typeof useTodoData>;
