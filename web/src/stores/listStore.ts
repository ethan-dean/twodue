import { State } from '../core/state';
import { eventService } from '../services/eventService';
import { laterListApi } from '../services/laterListApi';
import { EventType, type EventMessage, type Keyed, type LaterList } from '../types';
import type { LaterListTodo } from '../types';
import {
  byNamePure,
  completionChangedPure,
  numberedPure,
  removedPure,
  reorderedPure,
  sortedPure,
} from '../utils/ordering';
import { Keys } from './keys';
import type { Next } from './ledger';
import { Store } from './store';

export type Item = LaterListTodo & Keyed;

interface Lists {
  lists: LaterList[];
  items: ReadonlyMap<number, Item[]>;
}

const NONE: Item[] = [];

const orderedPure = (lists: LaterList[]): LaterList[] => byNamePure(lists, list => list.listName);

const itemsChangedPure = (state: Lists, id: number, change: Next<Item[]>): Lists => {
  const items = state.items.get(id);
  return items ? { ...state, items: new Map(state.items).set(id, change(items)) } : state;
};

const itemKeyPure = (item: LaterListTodo): string => `item-${item.id}`;

class ListStore extends Store<Lists> {
  readonly selectedId = new State<number | null>(null);
  private readonly keys = new Keys();
  private readonly preparing = new Set<number>();
  private readonly savedIds = new Map<string, number>();

  constructor() {
    super(() => ({ lists: [], items: new Map() }));
  }

  start(): void {
    void this.load(() => this.readLists());
  }

  listen(): void {
    eventService.subscribe([EventType.LATER_LIST_CHANGED], message => this.receive(message));
    eventService.onResume(() => void this.readAll());
  }

  override clear(): void {
    super.clear();
    this.keys.clear();
    this.savedIds.clear();
    this.preparing.clear();
    this.selectedId.write(null);
  }

  lists(): LaterList[] {
    return this.ledger.shown.read().lists;
  }

  items(id: number): Item[] {
    return this.ledger.shown.read().items.get(id) ?? NONE;
  }

  select(id: number | null): void {
    if (id === this.selectedId.read()) return;
    this.selectedId.write(id);
    if (id !== null) void this.load(() => this.readItems(id));
  }

  async prepare(id: number): Promise<void> {
    if (this.preparing.has(id) || this.ledger.shown.read().items.has(id)) return;
    this.preparing.add(id);
    const { fetch, apply } = this.reading(id);
    await this.preload({
      key: `prepare ${id}`,
      fetch,
      apply: (state: Lists, fetched: LaterListTodo[]) =>
        state.items.has(id) ? state : apply(state, fetched),
    });
    this.preparing.delete(id);
  }

  async create(listName: string): Promise<LaterList> {
    let created: LaterList | null = null;
    await this.request({
      apply: state => state,
      send: async () => {
        const list = await laterListApi.createList(listName);
        created = list;
        return state => ({ ...state, lists: orderedPure([...state.lists, list]) });
      },
    });
    return created!;
  }

  rename(id: number, listName: string): void {
    this.change({
      apply: state => ({
        ...state,
        lists: orderedPure(
          state.lists.map(list => (list.id === id ? { ...list, listName } : list))
        ),
      }),
      send: () => laterListApi.updateListName(id, listName).then(() => state => state),
    });
  }

  delete(id: number): void {
    this.change({
      apply: state => ({
        lists: state.lists.filter(list => list.id !== id),
        items: new Map([...state.items].filter(([listId]) => listId !== id)),
      }),
      send: () => laterListApi.deleteList(id).then(() => state => state),
    });
  }

  createItem(listId: number, text: string): Promise<void> {
    const { key, number } = this.keys.next();
    const added = { id: -number, key, text, isCompleted: false, completedAt: null, position: 0 };
    return this.request({
      apply: state =>
        itemsChangedPure(state, listId, items => numberedPure([...sortedPure(items), added])),
      send: async () => {
        const { id } = await laterListApi.createTodo(listId, text);
        this.keys.link(`item-${id}`, key);
        this.savedIds.set(key, id);
        return state =>
          itemsChangedPure(state, listId, items =>
            items.map(item => (item.key === key ? { ...item, id } : item))
          );
      },
    });
  }

  updateText(listId: number, item: Item, text: string): void {
    this.edit(
      listId,
      item,
      items => items.map(entry => (entry.key === item.key ? { ...entry, text } : entry)),
      id => laterListApi.updateTodoText(listId, id, text)
    );
  }

  updatePosition(listId: number, item: Item, index: number): void {
    this.edit(
      listId,
      item,
      items => reorderedPure(items, entry => entry.key === item.key, index),
      id => laterListApi.updateTodoPosition(listId, id, index)
    );
  }

  setCompleted(listId: number, item: Item, isCompleted: boolean): void {
    const completedAt = isCompleted ? new Date().toISOString() : null;
    this.edit(
      listId,
      item,
      items => completionChangedPure(items, entry => entry.key === item.key, completedAt),
      id =>
        isCompleted
          ? laterListApi.completeTodo(listId, id)
          : laterListApi.uncompleteTodo(listId, id)
    );
  }

  deleteItem(listId: number, item: Item): void {
    this.edit(
      listId,
      item,
      items => removedPure(items, entry => entry.key === item.key),
      id => laterListApi.deleteTodo(listId, id)
    );
  }

  protected async readAll(): Promise<void> {
    await this.readLists();
    await Promise.all([...this.ledger.shown.read().items.keys()].map(id => this.readItems(id)));
  }

  private edit(
    listId: number,
    item: Item,
    change: Next<Item[]>,
    request: (id: number) => Promise<unknown>
  ): void {
    this.change({
      apply: state => itemsChangedPure(state, listId, change),
      send: () => {
        const id = this.savedIds.get(item.key) ?? item.id;
        return id > 0 ? request(id).then(() => state => state) : null;
      },
    });
  }

  private readLists(): Promise<void> {
    const apply = (state: Lists, lists: LaterList[]): Lists => ({
      lists,
      items: new Map([...state.items].filter(([id]) => lists.some(list => list.id === id))),
    });
    return this.read({ key: 'lists', fetch: laterListApi.getAllLists, apply });
  }

  private readItems(id: number): Promise<void> {
    return this.read(this.reading(id), state => ({
      ...state,
      items: state.items.has(id) ? state.items : new Map(state.items).set(id, []),
    }));
  }

  private reading(id: number) {
    return {
      key: `items ${id}`,
      fetch: () => laterListApi.getTodosForList(id),
      apply: (state: Lists, fetched: LaterListTodo[]): Lists => ({
        ...state,
        items: new Map(state.items).set(id, this.keys.keyed(fetched, itemKeyPure)),
      }),
    };
  }

  private receive({ data: { action, listId } }: EventMessage): void {
    if (action !== 'TODOS_UPDATED') void this.readLists();
    else if (listId && this.ledger.shown.read().items.has(listId)) void this.readItems(listId);
  }
}

export const listStore = new ListStore();
