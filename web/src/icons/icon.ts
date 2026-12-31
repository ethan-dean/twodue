import { drawing } from '../core/element';
import { SHAPES } from './shapes';

export type IconName = keyof typeof SHAPES;

interface IconOptions {
  class?: string;
  color?: string;
  fill?: string;
  thickness?: number;
}

const drawn = new Map<string, SVGSVGElement>();

const draw = (name: IconName, size: number, options: IconOptions): SVGSVGElement =>
  drawing(
    'svg',
    {
      width: size,
      height: size,
      viewBox: '0 0 24 24',
      fill: options.fill ?? 'none',
      stroke: options.color ?? 'currentColor',
      'stroke-width': options.thickness ?? 2,
      'stroke-linecap': 'round',
      'stroke-linejoin': 'round',
      class: options.class ?? null,
      'aria-hidden': 'true',
    },
    ...SHAPES[name].map(([tag, attributes]) => drawing(tag, { ...attributes }))
  );

export const icon = (name: IconName, size: number, options: IconOptions = {}): Node => {
  const key = JSON.stringify([name, size, options]);
  const known = drawn.get(key);
  if (known) return known.cloneNode(true);
  const created = draw(name, size, options);
  drawn.set(key, created);
  return created.cloneNode(true);
};
