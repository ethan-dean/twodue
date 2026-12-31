import { after, listen } from './events';
import { flush, onLeave, Scope } from './state';
import {
  displacementPure,
  nearestPure,
  scrollSpeedPure,
  shiftedPure,
  type Closeness,
  type Point,
  type Rectangle,
} from './geometry';

const DISTANCE_MIN = 8;
const RETURN_MS = 250;
const SHIFT_MS = 200;
const CLICK_BLOCKED_MS = 50;
const FRAME_MS_MAX = 50;
const PLACEHOLDER = 'todo-placeholder';
const TYPING = 'input[type=text], textarea';

export interface DragOptions {
  closeness: () => Closeness;
  isEnabled: () => boolean;
  preview: (key: string) => HTMLElement;
  onOver?: (activeKey: string | null, overKey: string | null) => void;
  onDrop: (activeKey: string, overKey: string) => void;
}

interface Target {
  key: string;
  group: string | null;
  element: HTMLElement;
  box: Rectangle;
}

interface Dragging {
  active: Target;
  origin: Rectangle;
  targets: Target[];
  overlay: HTMLElement;
  overKey: string | null;
  scrollers: Element[];
  scrollStart: Point;
  intent: { back: Point; forward: Point };
}

const rectanglePure = ({ left, top, width, height }: DOMRect): Rectangle => ({
  left,
  top,
  width,
  height,
});

const isScrollable = (element: Element): boolean => {
  const { overflowX, overflowY } = getComputedStyle(element);
  return /auto|scroll/.test(overflowX + overflowY);
};

const scrollersOf = (element: Element): Element[] => {
  const scrollers: Element[] = [];
  const root = document.scrollingElement ?? document.documentElement;
  for (let next = element.parentElement; next && next !== root; next = next.parentElement) {
    if (next !== document.body && isScrollable(next)) scrollers.unshift(next);
  }
  return [root, ...scrollers];
};

const scrolled = (scrollers: Element[]): Point => ({
  x: scrollers.reduce((sum, scroller) => sum + scroller.scrollLeft, 0),
  y: scrollers.reduce((sum, scroller) => sum + scroller.scrollTop, 0),
});

const targetsIn = (container: HTMLElement): HTMLElement[] => [
  ...container.querySelectorAll<HTMLElement>('[data-drag-key], [data-drop-key]'),
];

const measured = (elements: HTMLElement[]): Target[] =>
  elements.map(element => ({
    key: element.dataset.dragKey ?? element.dataset.dropKey ?? '',
    group: element.dataset.dragGroup ?? null,
    element,
    box: rectanglePure(element.getBoundingClientRect()),
  }));

const blockClick = (scope: Scope): void => {
  scope.run(() => {
    const block = (event: Event): void => {
      event.stopPropagation();
      event.preventDefault();
    };
    listen(window, 'click', block, { capture: true });
    after(CLICK_BLOCKED_MS, () => scope.end());
  });
};

class Drag {
  private readonly container: HTMLElement;
  private readonly options: DragOptions;
  private readonly start: Point;
  private readonly row: HTMLElement;
  private readonly scope = new Scope();
  private pointer: Point;
  private dragging: Dragging | null = null;
  private frame = 0;
  private frameAt_ms = 0;

  constructor(container: HTMLElement, options: DragOptions, row: HTMLElement, start: Point) {
    this.container = container;
    this.options = options;
    this.row = row;
    this.start = start;
    this.pointer = start;
    this.scope.run(() => this.listen());
  }

  cancel(): void {
    this.finish(null);
  }

  private listen(): void {
    const prevent = (event: Event): void => event.preventDefault();
    const clearSelection = (): void => {
      if (this.dragging) document.getSelection()?.removeAllRanges();
    };
    listen(document, 'pointermove', event => this.move({ x: event.clientX, y: event.clientY }));
    listen(document, 'pointerup', () => this.finish(this.dragging?.overKey ?? null));
    listen(document, 'pointercancel', () => this.cancel());
    listen(document, 'keydown', event => event.key === 'Escape' && this.cancel());
    listen(document, 'selectionchange' as 'select', clearSelection);
    listen(document, 'visibilitychange' as 'blur', () => this.cancel());
    listen(document, 'scroll', () => this.requestFrame(), { capture: true });
    listen(window, 'resize', () => this.cancel());
    listen(window, 'contextmenu', prevent);
    listen(window, 'dragstart', prevent);
  }

  private move(pointer: Point): void {
    const previous = this.pointer;
    this.pointer = pointer;
    if (!this.dragging) {
      const distance = Math.hypot(pointer.x - this.start.x, pointer.y - this.start.y);
      if (distance < DISTANCE_MIN) return;
      if (!this.options.isEnabled()) {
        this.cancel();
        return;
      }
      this.begin();
    }
    const { intent } = this.dragging!;
    intent.back.x ||= Number(pointer.x < previous.x);
    intent.back.y ||= Number(pointer.y < previous.y);
    intent.forward.x ||= Number(pointer.x > previous.x);
    intent.forward.y ||= Number(pointer.y > previous.y);
    this.requestFrame();
  }

  private begin(): void {
    const targets = measured(targetsIn(this.container));
    const active = targets.find(target => target.element === this.row)!;
    const scrollers = scrollersOf(this.row);
    const overlay = document.createElement('div');
    const { left, top, width, height } = active.box;
    const place = `left:${left}px;top:${top}px;width:${width}px;height:${height}px`;
    overlay.style.cssText = `position:fixed;z-index:999;touch-action:none;${place}`;
    overlay.append(this.options.preview(active.key));
    this.container.append(overlay);
    active.element.classList.add(PLACEHOLDER);
    document.getSelection()?.removeAllRanges();
    this.dragging = {
      active,
      origin: active.box,
      targets,
      overlay,
      scrollers,
      overKey: null,
      scrollStart: scrolled(scrollers),
      intent: { back: { x: 0, y: 0 }, forward: { x: 0, y: 0 } },
    };
    this.frameAt_ms = performance.now();
  }

  private requestFrame(): void {
    if (this.frame !== 0 || !this.dragging) return;
    this.frame = window.requestAnimationFrame(now_ms => this.update(now_ms));
  }

  private remeasure(dragging: Dragging): boolean {
    const elements = targetsIn(this.container);
    const { targets, scrollers, scrollStart } = dragging;
    const isSame = targets.every(({ element }, index) => element === elements[index]);
    if (isSame && targets.length === elements.length) return true;
    if (!elements.includes(dragging.active.element)) return false;
    for (const element of elements) {
      element.style.setProperty('transition', 'none', 'important');
      element.style.transform = '';
    }
    const scroll = scrolled(scrollers);
    const by = { x: scroll.x - scrollStart.x, y: scroll.y - scrollStart.y };
    dragging.targets = measured(elements).map(target => ({
      ...target,
      box: shiftedPure(target.box, by),
    }));
    dragging.active = dragging.targets.find(({ element }) => element === this.row)!;
    dragging.overKey = null;
    return true;
  }

  private update(now_ms: number): void {
    this.frame = 0;
    const { dragging, pointer, start } = this;
    if (!dragging) return;
    if (!this.remeasure(dragging)) {
      this.cancel();
      return;
    }
    const elapsed_ms = Math.min(now_ms - this.frameAt_ms, FRAME_MS_MAX);
    this.frameAt_ms = now_ms;
    const speeds = dragging.scrollers.map(scroller => this.speedOf(dragging, scroller));
    const scroll = scrolled(dragging.scrollers);
    const { scrollStart, origin, targets, overlay } = dragging;
    const moved = { x: pointer.x - start.x, y: pointer.y - start.y };
    const inPage = {
      x: moved.x + scroll.x - scrollStart.x,
      y: moved.y + scroll.y - scrollStart.y,
    };
    overlay.style.transform = `translate3d(${moved.x}px, ${moved.y}px, 0)`;
    const boxes = targets.map(target => target.box);
    const nearest = nearestPure(shiftedPure(origin, inPage), boxes, this.options.closeness());
    this.setOver(dragging, targets[nearest].key);
    const fastest = speeds.findIndex(speed => speed.x !== 0 || speed.y !== 0);
    if (fastest === -1) return;
    const { x, y } = speeds[fastest];
    dragging.scrollers[fastest].scrollBy(x * elapsed_ms, y * elapsed_ms);
    this.requestFrame();
  }

  private speedOf({ intent }: Dragging, scroller: Element): Point {
    const isRoot = scroller === document.scrollingElement;
    const box = isRoot
      ? { left: 0, top: 0, width: window.innerWidth, height: window.innerHeight }
      : rectanglePure(scroller.getBoundingClientRect());
    const room = {
      back: { x: scroller.scrollLeft, y: scroller.scrollTop },
      forward: {
        x: scroller.scrollWidth - scroller.clientWidth - scroller.scrollLeft,
        y: scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop,
      },
    };
    return scrollSpeedPure(this.pointer, box, room, intent);
  }

  private setOver(dragging: Dragging, overKey: string): void {
    if (dragging.overKey === overKey) return;
    dragging.overKey = overKey;
    const { active, targets } = dragging;
    const group = targets.filter(target => target.group !== null && target.group === active.group);
    const from = group.indexOf(active);
    const over = group.findIndex(target => target.key === overKey);
    const boxes = group.map(target => target.box);
    group.forEach(({ element }, index) => {
      const distance = over === -1 ? 0 : displacementPure(boxes, index, from, over);
      element.style.transition = `transform ${SHIFT_MS}ms ease`;
      element.style.transform = distance === 0 ? '' : `translate3d(0px, ${distance}px, 0)`;
    });
    this.options.onOver?.(active.key, overKey);
  }

  private finish(overKey: string | null): void {
    window.cancelAnimationFrame(this.frame);
    this.scope.end();
    const { dragging } = this;
    this.dragging = null;
    if (current === this) current = null;
    if (!dragging) return;
    blockClick(new Scope());
    const { active, overlay, targets } = dragging;
    const from = overlay.getBoundingClientRect();
    for (const { element } of targets) settle(element);
    active.element.classList.remove(PLACEHOLDER);
    this.options.onOver?.(null, null);
    if (overKey !== null) this.options.onDrop(active.key, overKey);
    flush();
    this.returnOverlay(active.key, overlay, from);
  }

  private returnOverlay(key: string, overlay: HTMLElement, from: DOMRect): void {
    const rows = [...this.container.querySelectorAll<HTMLElement>('[data-drag-key]')];
    const row = rows.find(element => element.dataset.dragKey === key);
    if (!row) {
      overlay.remove();
      return;
    }
    const to = row.getBoundingClientRect();
    row.style.opacity = '0';
    overlay.style.cssText += `;transform:none;left:${to.left}px;top:${to.top}px`;
    const moved = `translate3d(${from.left - to.left}px, ${from.top - to.top}px, 0)`;
    const options = { duration: RETURN_MS, easing: 'ease' };
    const animation = overlay.animate([{ transform: moved }, { transform: 'none' }], options);
    const end = (): void => {
      row.style.opacity = '';
      overlay.remove();
    };
    animation.finished.then(end, end);
    returning = animation;
  }
}

const settle = (element: HTMLElement): void => {
  if (element.style.transform === '' && element.style.transition === '') return;
  element.style.setProperty('transition', 'none', 'important');
  element.style.transform = '';
  window.requestAnimationFrame(() => {
    window.requestAnimationFrame(() => element.style.removeProperty('transition'));
  });
};

let current: Drag | null = null;
let returning: Animation | null = null;

export const draggable = (container: HTMLElement, options: DragOptions) => {
  onLeave(() => {
    current?.cancel();
    returning?.finish();
  });
  return (event: PointerEvent): void => {
    const isTouch = event.pointerType === 'touch';
    if (isTouch || !event.isPrimary || event.button !== 0 || !options.isEnabled()) return;
    const target = event.target as Element;
    if (target.closest(TYPING)) return;
    const row = target.closest<HTMLElement>('[data-drag-key]');
    if (!row || !container.contains(row)) return;
    current?.cancel();
    returning?.finish();
    current = new Drag(container, options, row, { x: event.clientX, y: event.clientY });
  };
};
