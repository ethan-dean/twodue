import { assert } from './assert';

export interface Point {
  x: number;
  y: number;
}

export interface Rectangle {
  left: number;
  top: number;
  width: number;
  height: number;
}

export type Closeness = 'centre' | 'corners';

const SCROLL_EDGE = 0.2;
const SCROLL_SPEED = 2;

export const shiftedPure = (box: Rectangle, by: Point): Rectangle => ({
  ...box,
  left: box.left + by.x,
  top: box.top + by.y,
});

const pointsPure = ({ left, top, width, height }: Rectangle, closeness: Closeness): Point[] =>
  closeness === 'centre'
    ? [{ x: left + width / 2, y: top + height / 2 }]
    : [
        { x: left, y: top },
        { x: left + width, y: top },
        { x: left, y: top + height },
        { x: left + width, y: top + height },
      ];

const distancePure = (first: Point[], second: Point[]): number =>
  first.reduce(
    (sum, point, index) => sum + Math.hypot(point.x - second[index].x, point.y - second[index].y),
    0
  );

export const nearestPure = (box: Rectangle, targets: Rectangle[], closeness: Closeness): number => {
  assert(targets.length > 0, 'there is something to drop on');
  const points = pointsPure(box, closeness);
  const distances = targets.map(target => distancePure(points, pointsPure(target, closeness)));
  return distances.indexOf(Math.min(...distances));
};

const gapPure = (boxes: Rectangle[], index: number, from: number): number => {
  const previous = boxes[index - 1];
  const next = boxes[index + 1];
  const box = boxes[index];
  const above = previous ? box.top - (previous.top + previous.height) : null;
  const below = next ? next.top - (box.top + box.height) : null;
  return (from < index ? (above ?? below) : (below ?? above)) ?? 0;
};

export const displacementPure = (
  boxes: Rectangle[],
  index: number,
  from: number,
  over: number
): number => {
  assert(from >= 0 && over >= 0, 'both rows are in the list');
  const active = boxes[from];
  if (index === from) {
    if (from === over) return 0;
    const target = boxes[over];
    if (from > over) return target.top - active.top;
    return target.top + target.height - (active.top + active.height);
  }
  if (index > from && index <= over) return -active.height - gapPure(boxes, index, from);
  if (index < from && index >= over) return active.height + gapPure(boxes, index, from);
  return 0;
};

interface Sides<T> {
  back: T;
  forward: T;
}

const axisSpeedPure = (
  position: number,
  start: number,
  length: number,
  room: Sides<number>,
  intent: Sides<number>
): number => {
  const edge = length * SCROLL_EDGE;
  if (room.back > 0 && intent.back && position <= start + edge) {
    return (-SCROLL_SPEED * (start + edge - position)) / edge;
  }
  const end = start + length - edge;
  if (room.forward > 1 && intent.forward && position >= end) {
    return (SCROLL_SPEED * (position - end)) / edge;
  }
  return 0;
};

export const scrollSpeedPure = (
  pointer: Point,
  box: Rectangle,
  room: Sides<Point>,
  intent: Sides<Point>
): Point => ({
  x: axisSpeedPure(
    pointer.x,
    box.left,
    box.width,
    { back: room.back.x, forward: room.forward.x },
    { back: intent.back.x, forward: intent.forward.x }
  ),
  y: axisSpeedPure(
    pointer.y,
    box.top,
    box.height,
    { back: room.back.y, forward: room.forward.y },
    { back: intent.back.y, forward: intent.forward.y }
  ),
});
