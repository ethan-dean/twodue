import { useCallback, useEffect, useState } from 'react';
import { laterListApi } from '../services/laterListApi';
import { EventType, type EventMessage, type LaterList, type LaterListTodo } from '../types';
import { useEvents } from './useEvents';
import { useStore } from './useStore';

const EVENT_TYPES = [EventType.LATER_LIST_CHANGED];

export const useListData = (isAuthenticated: boolean) => {
  const [lists, setLists] = useState<LaterList[]>([]);
  const [currentListId, setCurrentListId] = useState<number | null>(null);
  const [todos, setTodos] = useState<Map<number, LaterListTodo[]>>(new Map());
  const { error, isLoading, read, load, mutate } = useStore();

  const readLists = useCallback(
    (): Promise<void> => read('lists', laterListApi.getAllLists, setLists),
    [read]
  );

  const readItems = useCallback(
    (listId: number): Promise<void> =>
      read(
        `items ${listId}`,
        () => laterListApi.getTodosForList(listId),
        items => setTodos(previous => new Map(previous).set(listId, items))
      ),
    [read]
  );

  const onEvent = useCallback(
    ({ data }: EventMessage): void => {
      if (data.action !== 'TODOS_UPDATED') void readLists();
      else if (data.listId && data.listId === currentListId) void readItems(data.listId);
    },
    [currentListId, readLists, readItems]
  );

  useEffect(() => {
    if (isAuthenticated) void load(readLists);
  }, [isAuthenticated, load, readLists]);
  useEffect(() => {
    if (isAuthenticated && currentListId !== null) void load(() => readItems(currentListId));
  }, [isAuthenticated, currentListId, load, readItems]);
  useEvents(isAuthenticated, EVENT_TYPES, onEvent);

  const changeItems = (listId: number, change: (items: LaterListTodo[]) => LaterListTodo[]) =>
    setTodos(previous => new Map(previous).set(listId, change(previous.get(listId) ?? [])));

  const mutateLists = (action: () => Promise<void>): Promise<void> => mutate(action, readLists);

  const mutateItems = (listId: number, action: () => Promise<void>): Promise<void> =>
    mutate(action, () => readItems(listId));

  return {
    ...{ lists, setLists, todos, changeItems, currentListId, setCurrentListId },
    ...{ error, isLoading, mutateLists, mutateItems },
  };
};

export type ListData = ReturnType<typeof useListData>;
