import { laterListApi } from '../services/laterListApi';
import type { LaterList } from '../types';
import { completionChangedPure, removedPure, reorderedPure } from '../utils/ordering';
import type { ListData } from './useListData';

const byNamePure = (lists: LaterList[]): LaterList[] =>
  [...lists].sort((first, second) => first.listName.localeCompare(second.listName));

export const useListChanges = (data: ListData) => ({
  createList: async (listName: string): Promise<LaterList> => {
    let created: LaterList | undefined;
    await data.mutateLists(async () => {
      const list = await laterListApi.createList(listName);
      data.setLists(lists => byNamePure([...lists, list]));
      created = list;
    });
    return created!;
  },

  updateListName: (listId: number, listName: string): Promise<void> =>
    data.mutateLists(async () => {
      data.setLists(lists =>
        byNamePure(lists.map(list => (list.id === listId ? { ...list, listName } : list)))
      );
      await laterListApi.updateListName(listId, listName);
    }),

  deleteList: (listId: number): Promise<void> =>
    data.mutateLists(async () => {
      data.setLists(lists => lists.filter(list => list.id !== listId));
      await laterListApi.deleteList(listId);
    }),
});

export const useItemChanges = ({ changeItems, mutateItems }: ListData) => ({
  createTodo: (listId: number, text: string): Promise<void> =>
    mutateItems(listId, async () => {
      const created = await laterListApi.createTodo(listId, text);
      changeItems(listId, items => [...items, created]);
    }),

  updateTodoText: (listId: number, id: number, text: string): Promise<void> =>
    mutateItems(listId, async () => {
      changeItems(listId, items => items.map(item => (item.id === id ? { ...item, text } : item)));
      await laterListApi.updateTodoText(listId, id, text);
    }),

  updateTodoPosition: (listId: number, id: number, index: number): Promise<void> =>
    mutateItems(listId, async () => {
      changeItems(listId, items => reorderedPure(items, item => item.id === id, index));
      await laterListApi.updateTodoPosition(listId, id, index);
    }),

  completeTodo: (listId: number, id: number): Promise<void> =>
    mutateItems(listId, async () => {
      const completedAt = new Date().toISOString();
      changeItems(listId, items =>
        completionChangedPure(items, item => item.id === id, completedAt)
      );
      await laterListApi.completeTodo(listId, id);
    }),

  uncompleteTodo: (listId: number, id: number): Promise<void> =>
    mutateItems(listId, async () => {
      changeItems(listId, items => completionChangedPure(items, item => item.id === id, null));
      await laterListApi.uncompleteTodo(listId, id);
    }),

  deleteTodo: (listId: number, id: number): Promise<void> =>
    mutateItems(listId, async () => {
      changeItems(listId, items => removedPure(items, item => item.id === id));
      await laterListApi.deleteTodo(listId, id);
    }),
});
