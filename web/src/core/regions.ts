import { assert } from './assert';
import { nodesOf, type Child } from './element';
import { stayingPure } from './order';
import { onLeave, Scope, State, watch } from './state';

interface Row<T> {
  item: State<T>;
  scope: Scope;
  node: HTMLElement;
  position: number;
}

const markers = (): { fragment: DocumentFragment; start: Comment; end: Comment } => {
  const fragment = document.createDocumentFragment();
  const start = document.createComment('');
  const end = document.createComment('');
  fragment.append(start, end);
  return { fragment, start, end };
};

const clear = (start: Node, end: Node): void => {
  while (start.nextSibling !== end) {
    assert(start.nextSibling !== null, 'the markers share a parent');
    start.nextSibling.remove();
  }
};

export const region = <T>(read: () => T, render: (value: T) => Child): Node => {
  const { fragment, start, end } = markers();
  watch(read, value => {
    clear(start, end);
    end.before(...nodesOf(render(value)));
  });
  return fragment;
};

export const show = (read: () => boolean, render: () => Child, otherwise?: () => Child): Node =>
  region(read, isShown => (isShown ? render() : otherwise?.()));

const newRow = <T>(value: T, render: (item: State<T>) => HTMLElement): Row<T> => {
  const item = new State(value);
  const scope = new Scope();
  return { item, scope, node: scope.run(() => render(item)), position: -1 };
};

const removeRow = <T>(row: Row<T>): void => {
  row.scope.end();
  row.node.remove();
};

const arrange = <T>(rows: Row<T>[], end: Node): void => {
  const focusedNode = document.activeElement;
  const pinned = rows.findIndex(row => row.position !== -1 && row.node.contains(focusedNode));
  const staying = stayingPure(
    rows.map(row => row.position),
    pinned
  );
  let next = end;
  for (let index = rows.length - 1; index >= 0; index -= 1) {
    const { node } = rows[index];
    if (!staying.has(index)) end.parentNode!.insertBefore(node, next);
    next = node;
    rows[index].position = index;
  }
};

export const each = <T>(
  read: () => T[],
  keyPure: (item: T) => string | number,
  render: (item: State<T>) => HTMLElement
): Node => {
  const { fragment, end } = markers();
  let rows = new Map<string | number, Row<T>>();
  onLeave(() => rows.forEach(row => row.scope.end()));
  watch(read, items => {
    const next = new Map<string | number, Row<T>>();
    for (const item of items) {
      const key = keyPure(item);
      assert(!next.has(key), `the key ${key} is used once`);
      const row = rows.get(key) ?? newRow(item, render);
      row.item.write(item);
      next.set(key, row);
    }
    rows.forEach((row, key) => {
      if (!next.has(key)) removeRow(row);
    });
    rows = next;
    arrange([...rows.values()], end);
  });
  return fragment;
};
