import { flush, onLeave } from './state';

interface HandledEvents {
  click: MouseEvent;
  dblclick: MouseEvent;
  mousedown: MouseEvent;
  pointerdown: PointerEvent;
  pointerover: PointerEvent;
  touchstart: TouchEvent;
  touchend: TouchEvent;
  touchcancel: TouchEvent;
  dragstart: DragEvent;
  dragend: DragEvent;
  dragover: DragEvent;
  drop: DragEvent;
  input: Event;
  change: Event;
  submit: SubmitEvent;
  keydown: KeyboardEvent;
  focusin: FocusEvent;
  focusout: FocusEvent;
}

export type Handlers = {
  [Type in keyof HandledEvents]?: (event: HandledEvents[Type]) => void;
};

const TYPES: readonly (keyof HandledEvents)[] = [
  'click',
  'dblclick',
  'mousedown',
  'pointerdown',
  'pointerover',
  'touchstart',
  'touchend',
  'touchcancel',
  'dragstart',
  'dragend',
  'dragover',
  'drop',
  'input',
  'change',
  'submit',
  'keydown',
  'focusin',
  'focusout',
];

const handlersByElement = new WeakMap<EventTarget, Handlers>();

export const handle = (element: Element, handlers: Handlers): void => {
  handlersByElement.set(element, handlers);
};

const isDisabledPure = (target: EventTarget): boolean =>
  target instanceof HTMLButtonElement && target.disabled;

const dispatch = (event: Event): void => {
  const type = event.type as keyof HandledEvents;
  try {
    for (const target of event.composedPath()) {
      const handler = handlersByElement.get(target)?.[type] as ((event: Event) => void) | undefined;
      if (handler && !isDisabledPure(target)) handler(event);
      if (event.cancelBubble) return;
    }
  } finally {
    flush();
  }
};

export const startEvents = (): void => {
  for (const type of TYPES) document.addEventListener(type, dispatch);
};

export const listen = <Type extends keyof WindowEventMap>(
  target: Window | Document | MediaQueryList,
  type: Type,
  handler: (event: WindowEventMap[Type]) => void,
  options: AddEventListenerOptions = {}
): void => {
  const listener = (event: Event): void => {
    handler(event as WindowEventMap[Type]);
    flush();
  };
  target.addEventListener(type, listener, options);
  onLeave(() => target.removeEventListener(type, listener, options));
};

export const after = (delay_ms: number, work: () => void): void => {
  const timer = window.setTimeout(() => {
    work();
    flush();
  }, delay_ms);
  onLeave(() => window.clearTimeout(timer));
};

export class Timer {
  private timer = 0;

  constructor() {
    onLeave(() => this.stop());
  }

  start(delay_ms: number, work: () => void): void {
    this.stop();
    this.timer = window.setTimeout(() => {
      work();
      flush();
    }, delay_ms);
  }

  stop(): void {
    window.clearTimeout(this.timer);
  }
}

export const valueOf = (event: Event): string => (event.target as HTMLInputElement).value;

export const once =
  (handler: () => void) =>
  (event: MouseEvent): void => {
    if (event.detail <= 1) handler();
  };
