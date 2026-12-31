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
import type { Next, Reading } from './ledger';
import { readingPure, Store } from './store';

export type Item = LaterListTodo & Keyed;

interface Lists {
  lists: LaterList[];
  items: ReadonlyMap<number, Item[]>;
}

const NONE: Item[] = [];
const INDEX = 'lists';
const LIST_PREFIX = 'list ';

const listPartPure = (id: number): string => `${LIST_PREFIX}${id}`;

const itemContentPure = ({ id, text, isCompleted }: Item): unknown[] => [id, text, isCompleted];

const contentPure = (state: Lists, part: string): string => {
  if (part === INDEX) return JSON.stringify(state.lists.map(list => [list.id, list.listName]));
  const items = state.items.get(Number(part.slice(LIST_PREFIX.length))) ?? NONE;
  return JSON.stringify(sortedPure(items).map(itemContentPure));
};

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
    super(() => ({ lists: [], items: new Map() }), {
      partsPure: ({ items }) => [INDEX, ...[...items.keys()].map(listPartPure)],
      isSamePure: (before, after, part) => contentPure(before, part) === contentPure(after, part),
    });
  }

  start(): void {
    void this.load(() => this.read(this.listsReading()));
  }

  listen(): void {
    eventService.subscribe([EventType.LATER_LIST_CHANGED], message => this.receive(message));
    eventService.onResume(() => this.ledger.readAgain());
  }

  override clear(): void {
    super.clear();
    this.keys.clear();
    this.savedIds.clear();
    this.preparing.clear();
    this.selectedId.write(null);
  }

  lists(): LaterList[] {
    return this.shown.read().lists;
  }

  items(id: number): Item[] {
    return this.shown.read().items.get(id) ?? NONE;
  }

  select(id: number | null): void {
    if (id === this.selectedId.read()) return;
    this.selectedId.write(id);
    if (id !== null) void this.load(() => this.readItems(id));
  }

  async prepare(id: number): Promise<void> {
    if (this.preparing.has(id) || this.shown.read().items.has(id)) return;
    this.preparing.add(id);
    await this.preload(this.reading(id));
    this.preparing.delete(id);
  }

  async create(listName: string): Promise<LaterList> {
    let created: LaterList | null = null;
    await this.request({
      parts: [INDEX],
      apply: state => state,
      send: async (_, version) => {
        const list = await laterListApi.createList(version, listName);
        created = list;
        return state => ({ ...state, lists: orderedPure([...state.lists, list]) });
      },
    });
    return created!;
  }

  rename(id: number, listName: string): void {
    this.change({
      parts: [INDEX],
      apply: state => ({
        ...state,
        lists: orderedPure(
          state.lists.map(list => (list.id === id ? { ...list, listName } : list))
        ),
      }),
      send: (_, version) =>
        laterListApi.updateListName(version, id, listName).then(() => state => state),
    });
  }

  delete(id: number): void {
    this.change({
      parts: [INDEX],
      apply: state => ({
        lists: state.lists.filter(list => list.id !== id),
        items: new Map([...state.items].filter(([listId]) => listId !== id)),
      }),
      send: (_, version) => laterListApi.deleteList(version, id).then(() => state => state),
    });
  }

  createItem(listId: number, text: string): Promise<void> {
    const { key, number } = this.keys.next();
    const added = { id: -number, key, text, isCompleted: false, completedAt: null, position: 0 };
    return this.request({
      parts: [listPartPure(listId)],
      apply: state =>
        itemsChangedPure(state, listId, items => numberedPure([...sortedPure(items), added])),
      send: async (_, version) => {
        const { id } = await laterListApi.createTodo(version, listId, text);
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
      (id, version) => laterListApi.updateTodoText(version, listId, id, text)
    );
  }

  updatePosition(listId: number, item: Item, index: number): void {
    this.edit(
      listId,
      item,
      items => reorderedPure(items, entry => entry.key === item.key, index),
      (id, version) => laterListApi.updateTodoPosition(version, listId, id, index)
    );
  }

  setCompleted(listId: number, item: Item, isCompleted: boolean): void {
    const completedAt = isCompleted ? new Date().toISOString() : null;
    this.edit(
      listId,
      item,
      items => completionChangedPure(items, entry => entry.key === item.key, completedAt),
      (id, version) =>
        isCompleted
          ? laterListApi.completeTodo(version, listId, id)
          : laterListApi.uncompleteTodo(version, listId, id)
    );
  }

  deleteItem(listId: number, item: Item): void {
    this.edit(
      listId,
      item,
      items => removedPure(items, entry => entry.key === item.key),
      (id, version) => laterListApi.deleteTodo(version, listId, id)
    );
  }

  protected base(): string[] {
    return [INDEX];
  }

  protected readings(parts: string[]): Reading<Lists>[] {
    if (parts.includes(INDEX)) return [this.listsReading()];
    return parts.map(part => this.reading(Number(part.slice(LIST_PREFIX.length))));
  }

  private edit(
    listId: number,
    item: Item,
    change: Next<Item[]>,
    request: (id: number, version: number) => Promise<unknown>
  ): void {
    this.change({
      parts: [listPartPure(listId)],
      apply: state => itemsChangedPure(state, listId, change),
      send: (_, version) => {
        const id = this.savedIds.get(item.key) ?? item.id;
        return id > 0 ? request(id, version).then(() => state => state) : null;
      },
    });
  }

  private listsReading(): Reading<Lists> {
    return readingPure(INDEX, [INDEX], laterListApi.getAllLists, (state: Lists, lists) => ({
      lists,
      items: new Map([...state.items].filter(([id]) => lists.some(list => list.id === id))),
    }));
  }

  private readItems(id: number): Promise<void> {
    return this.read(this.reading(id), state => ({
      ...state,
      items: state.items.has(id) ? state.items : new Map(state.items).set(id, []),
    }));
  }

  private reading(id: number): Reading<Lists> {
    const part = listPartPure(id);
    return readingPure(
      part,
      [part],
      () => laterListApi.getTodosForList(id),
      (state, fetched) => ({
        ...state,
        items: new Map(state.items).set(id, this.keys.keyed(fetched, itemKeyPure)),
      })
    );
  }

  private receive({ version, data: { action, listId } }: EventMessage): void {
    const isNamed = (part: string): boolean =>
      part === INDEX
        ? action !== 'TODOS_UPDATED'
        : Boolean(listId) && part === listPartPure(listId!);
    this.ledger.hear({ version, isNamed });
  }
}

export const listStore = new ListStore();
