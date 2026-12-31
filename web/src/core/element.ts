import { handle, type Handlers } from './events';
import { watch, whenShown } from './state';

export type Live<T> = T | (() => T);

export type Child = Node | string | number | null | false | undefined | (() => string) | Child[];

type Attribute = string | number | boolean | null | undefined;

export interface Attributes {
  on?: Handlers;
  style?: Record<string, Live<string>>;
  class?: Live<string | null>;
  [name: string]: Live<Attribute> | Handlers | Record<string, Live<string>> | undefined;
}

const PROPERTIES = new Set(['value', 'checked', 'disabled']);
const NESTING_MAX = 10;
const SVG = 'http://www.w3.org/2000/svg';

const setAttribute = (element: Element, name: string, value: Attribute): void => {
  if (PROPERTIES.has(name)) {
    (element as unknown as Record<string, Attribute>)[name] = value;
  } else if (value === null || value === undefined || value === false) {
    element.removeAttribute(name);
  } else {
    element.setAttribute(name, value === true ? '' : String(value));
  }
};

const bind = <T>(value: Live<T>, apply: (value: T) => void): void => {
  if (typeof value === 'function') watch(value as () => T, apply);
  else apply(value);
};

const setAttributes = (element: HTMLElement | SVGElement, attributes: Attributes): void => {
  const { on, style, ...rest } = attributes;
  if (on) handle(element, on);
  for (const [name, value] of Object.entries(style ?? {})) {
    bind(value, text => element.style.setProperty(name, text));
  }
  for (const [name, value] of Object.entries(rest)) {
    bind(value as Live<Attribute>, attribute => setAttribute(element, name, attribute));
  }
};

const liveText = (read: () => string): Text => {
  const node = document.createTextNode('');
  watch(read, text => {
    node.data = text;
  });
  return node;
};

export const nodesOf = (child: Child): Node[] => {
  const nodes: Node[] = [];
  const entries = ([child] as unknown[]).flat(NESTING_MAX) as Exclude<Child, Child[]>[];
  for (const entry of entries) {
    if (entry === null || entry === undefined || entry === false) continue;
    if (typeof entry === 'function') nodes.push(liveText(entry));
    else if (entry instanceof Node) nodes.push(entry);
    else nodes.push(document.createTextNode(String(entry)));
  }
  return nodes;
};

export const element = <Tag extends keyof HTMLElementTagNameMap>(
  tag: Tag,
  attributes: Attributes = {},
  ...children: Child[]
): HTMLElementTagNameMap[Tag] => {
  const created = document.createElement(tag);
  created.append(...nodesOf(children));
  setAttributes(created, attributes);
  return created;
};

export const drawing = <Tag extends keyof SVGElementTagNameMap>(
  tag: Tag,
  attributes: Attributes = {},
  ...children: Child[]
): SVGElementTagNameMap[Tag] => {
  const created = document.createElementNS(SVG, tag);
  created.append(...nodesOf(children));
  setAttributes(created, attributes);
  return created;
};

export const focused = <T extends HTMLElement>(target: T): T => {
  whenShown(() => target.focus());
  return target;
};
