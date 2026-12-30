interface Positioned {
  position: number;
}

interface Completable extends Positioned {
  isCompleted: boolean;
  completedAt: string | null;
}

export const sortedPure = <T extends Positioned>(items: T[]): T[] =>
  [...items].sort((first, second) => first.position - second.position);

export const numberedPure = <T extends Positioned>(items: T[]): T[] =>
  items.map((item, index) => ({ ...item, position: index + 1 }));

export const reorderedPure = <T extends Positioned>(
  items: T[],
  isMoved: (item: T) => boolean,
  index: number
): T[] => {
  const ordered = sortedPure(items);
  const from = ordered.findIndex(isMoved);
  if (from === -1 || from === index) return items;
  const [moved] = ordered.splice(from, 1);
  ordered.splice(index, 0, moved);
  return numberedPure(ordered);
};

export const insertedUnfinishedPure = <T extends Completable>(items: T[], added: T): T[] => {
  const ordered = sortedPure(items);
  const finished = ordered.findIndex(item => item.isCompleted);
  ordered.splice(finished === -1 ? ordered.length : finished, 0, added);
  return numberedPure(ordered);
};

export const completionChangedPure = <T extends Completable>(
  items: T[],
  isChanged: (item: T) => boolean,
  completedAt: string | null
): T[] => {
  const changed = items.find(isChanged);
  if (!changed) return items;
  return insertedUnfinishedPure(
    items.filter(item => !isChanged(item)),
    { ...changed, isCompleted: completedAt !== null, completedAt }
  );
};

export const removedPure = <T extends Positioned>(
  items: T[],
  isRemoved: (item: T) => boolean
): T[] => numberedPure(sortedPure(items).filter(item => !isRemoved(item)));
