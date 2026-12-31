import { assert } from './assert';

const NEW = -1;

const isBeside = (positions: number[], index: number, pinned: number): boolean => {
  if (pinned === NEW || index === pinned) return true;
  return index < pinned === positions[index] < positions[pinned];
};

export const stayingPure = (positions: number[], pinned: number): Set<number> => {
  assert(pinned >= NEW && pinned < positions.length, 'the pinned row is in the list');
  const tails: number[] = [];
  const previous = new Map<number, number>();
  positions.forEach((position, index) => {
    if (position === NEW || !isBeside(positions, index, pinned)) return;
    let low = 0;
    let high = tails.length;
    while (low < high) {
      const middle = (low + high) >>> 1;
      if (positions[tails[middle]] < position) low = middle + 1;
      else high = middle;
    }
    if (low > 0) previous.set(index, tails[low - 1]);
    tails[low] = index;
  });
  const staying = new Set<number>();
  let next = tails.at(-1);
  while (next !== undefined && staying.size < positions.length) {
    staying.add(next);
    next = previous.get(next);
  }
  return staying;
};
