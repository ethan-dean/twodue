type Channels = [number, number, number];

export interface AccentColors {
  primary: string;
  hover: string;
  light: string;
}

const channelsPure = (hex: string): Channels => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

export const isHexColorPure = (text: string): boolean => /^#[0-9A-Fa-f]{6}$/.test(text);

const brightenedPure = (hex: string, amount: number): string => {
  const channels = channelsPure(hex).map(channel =>
    Math.max(0, Math.min(255, channel + amount))
      .toString(16)
      .padStart(2, '0')
  );
  return `#${channels.join('')}`;
};

export const accentColorsPure = (hex: string, isDark: boolean): AccentColors => {
  const primary = isDark ? brightenedPure(hex, 38) : hex;
  return {
    primary,
    hover: brightenedPure(hex, isDark ? 55 : -25),
    light: `rgba(${channelsPure(primary).join(', ')}, 0.1)`,
  };
};
