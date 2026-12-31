const PHRASE = /\s+every\s+(?:day|(?:other\s+)?week|month|year)\s*$/i;

export interface Phrase {
  text: string;
  isRecurring: boolean;
}

export const phrasePure = (text: string): Phrase => {
  const stripped = text.replace(PHRASE, '');
  if (stripped === text) return { text, isRecurring: false };
  return { text: stripped.trim(), isRecurring: true };
};
