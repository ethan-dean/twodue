type Channels = [number, number, number];

const LUMINANCE_OF_LIGHTEST_TENTH = 0.6613;

export interface AccentColors {
  primary: string;
  hover: string;
  light: string;
  isLight: boolean;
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

const linearPure = (channel: number): number => {
  const share = channel / 255;
  return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
};

const luminancePure = (hex: string): number => {
  const [red, green, blue] = channelsPure(hex).map(linearPure);
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
};

export const accentColorsPure = (hex: string, isDark: boolean): AccentColors => {
  const primary = isDark ? brightenedPure(hex, 38) : hex;
  return {
    primary,
    hover: brightenedPure(hex, isDark ? 55 : -25),
    light: `rgba(${channelsPure(primary).join(', ')}, 0.1)`,
    isLight: luminancePure(primary) >= LUMINANCE_OF_LIGHTEST_TENTH,
  };
};
