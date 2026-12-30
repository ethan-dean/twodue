export const classesPure = (...names: (string | false | null | undefined)[]): string =>
  names.filter(Boolean).join(' ');
