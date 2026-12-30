import { useCallback, useEffect, useState } from 'react';
import { routineApi } from '../services/routineApi';
import {
  EventType,
  type EventMessage,
  type PendingRoutinePrompt,
  type Routine,
  type RoutineAnalytics,
  type RoutineCompletion,
  type RoutineDetail,
} from '../types';
import { useEvents } from './useEvents';
import { useStore, type Store } from './useStore';

const EVENT_TYPES = [EventType.ROUTINE_CHANGED];

const useRoutineRecords = (read: Store['read']) => {
  const [routineDetails, setDetails] = useState<Map<number, RoutineDetail>>(new Map());
  const [activeExecutions, setExecutions] = useState<Map<number, RoutineCompletion | null>>(
    new Map()
  );
  const [analytics, setAnalytics] = useState<Map<number, RoutineAnalytics>>(new Map());

  const readDetail = useCallback(
    (id: number): Promise<void> =>
      read(
        `detail ${id}`,
        () => routineApi.getRoutineDetail(id),
        detail => setDetails(previous => new Map(previous).set(id, detail))
      ),
    [read]
  );

  const loadActiveExecution = useCallback(
    (id: number): Promise<void> =>
      read(
        `execution ${id}`,
        () => routineApi.getActiveExecution(id),
        execution => setExecutions(previous => new Map(previous).set(id, execution))
      ),
    [read]
  );

  const loadAnalytics = useCallback(
    (id: number, startDate: string, endDate: string): Promise<void> =>
      read(
        `analytics ${id}`,
        () => routineApi.getAnalytics(id, startDate, endDate),
        result => setAnalytics(previous => new Map(previous).set(id, result))
      ),
    [read]
  );

  return {
    ...{ routineDetails, setDetails, activeExecutions, setExecutions, analytics },
    ...{ readDetail, loadActiveExecution, loadAnalytics },
  };
};

export const useRoutineData = (isAuthenticated: boolean) => {
  const [routines, setRoutines] = useState<Routine[]>([]);
  const [pendingPrompts, setPendingPrompts] = useState<PendingRoutinePrompt[]>([]);
  const { error, isLoading, read, load, mutate } = useStore();
  const records = useRoutineRecords(read);
  const { routineDetails, readDetail, loadActiveExecution } = records;

  const readRoutines = useCallback(
    (): Promise<void> => read('routines', routineApi.getAllRoutines, setRoutines),
    [read]
  );

  const loadRoutineDetail = useCallback(
    (id: number): Promise<void> => load(() => readDetail(id)),
    [load, readDetail]
  );

  const onEvent = useCallback(
    ({ data: { routineId, action } }: EventMessage): void => {
      if (!action?.startsWith('ROUTINE_')) {
        if (routineId) void loadActiveExecution(routineId);
        return;
      }
      void readRoutines();
      if (action === 'ROUTINE_UPDATED' && routineId && routineDetails.has(routineId)) {
        void readDetail(routineId);
      }
    },
    [routineDetails, readRoutines, readDetail, loadActiveExecution]
  );

  useEffect(() => {
    if (!isAuthenticated) return;
    void load(readRoutines);
    void read('prompts', routineApi.getPendingPrompts, setPendingPrompts);
  }, [isAuthenticated, load, read, readRoutines]);
  useEvents(isAuthenticated, EVENT_TYPES, onEvent);

  return {
    ...records,
    ...{ routines, setRoutines, pendingPrompts, setPendingPrompts },
    ...{ error, isLoading, mutate, readRoutines, loadRoutineDetail },
  };
};

export type RoutineData = ReturnType<typeof useRoutineData>;
