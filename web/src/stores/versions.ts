export type Versions = ReadonlyMap<string, number>;

export const lowestPure = (versions: Versions, fallback: number): number =>
  versions.size === 0 ? fallback : Math.min(...versions.values());

export const behindPure = (versions: Versions, newest: number): string[] =>
  [...versions].filter(([, version]) => version < newest).map(([part]) => part);

export const heardPure = (
  versions: Versions,
  heard: number,
  isNamed: (part: string) => boolean
): Versions =>
  new Map(
    [...versions].map(([part, version]) => [
      part,
      version + 1 === heard && !isNamed(part) ? heard : version,
    ])
  );
