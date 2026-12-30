import React, { useRef } from 'react';
import { Check, Plus } from 'lucide-react';
import { useTheme } from '../context/ThemeContext';
import { userApi } from '../services/userApi';
import { classesPure } from '../utils/classes';

const SAVE_DELAY_MS = 500;
const DEFAULT_COLOR = '#4CAF50';
const PRESET_COLORS = [
  { hex: '#4CAF50', dark: '#81C784', label: 'Green' },
  { hex: '#2196F3', dark: '#64B5F6', label: 'Blue' },
  { hex: '#9C27B0', dark: '#CE93D8', label: 'Purple' },
  { hex: '#F44336', dark: '#EF9A9A', label: 'Red' },
  { hex: '#FF9800', dark: '#FFCC80', label: 'Orange' },
  { hex: '#009688', dark: '#80CBC4', label: 'Teal' },
  { hex: '#E91E63', dark: '#F48FB1', label: 'Pink' },
];

interface SwatchProps {
  isSelected: boolean;
  onSelect: (hex: string) => void;
}

const PresetSwatch: React.FC<SwatchProps & { color: (typeof PRESET_COLORS)[number] }> = ({
  color,
  isSelected,
  onSelect,
}) => {
  const clip = `clip-${color.hex.slice(1)}`;
  return (
    <button
      className={classesPure('color-swatch', isSelected && 'selected')}
      onClick={() => onSelect(color.hex)}
      title={color.label}
      type="button"
    >
      <svg viewBox="0 0 32 32" width="32" height="32">
        <defs>
          <clipPath id={clip}>
            <circle cx="16" cy="16" r="15" />
          </clipPath>
        </defs>
        <g clipPath={`url(#${clip})`}>
          <circle cx="16" cy="16" r="15" fill={color.dark} />
          <polygon points="0,0 32,0 0,32" fill={color.hex} />
        </g>
      </svg>
      {isSelected && (
        <span className="swatch-check">
          <Check size={14} strokeWidth={3} color="#fff" />
        </span>
      )}
    </button>
  );
};

const RainbowRing: React.FC<{ isSelected: boolean; color: string }> = ({ isSelected, color }) => (
  <svg viewBox="0 0 36 36" width="36" height="36">
    <defs>
      <linearGradient id="rainbow-ring" gradientTransform="rotate(0)">
        <stop offset="0%" stopColor="#F44336" />
        <stop offset="17%" stopColor="#FF9800" />
        <stop offset="33%" stopColor="#FFEB3B" />
        <stop offset="50%" stopColor="#4CAF50" />
        <stop offset="67%" stopColor="#2196F3" />
        <stop offset="83%" stopColor="#9C27B0" />
        <stop offset="100%" stopColor="#F44336" />
      </linearGradient>
      <clipPath id="clip-custom-inner">
        <circle cx="18" cy="18" r={isSelected ? 13.5 : 14.5} />
      </clipPath>
    </defs>
    <circle cx="18" cy="18" r="17" fill="url(#rainbow-ring)" />
    <g clipPath="url(#clip-custom-inner)">
      <circle cx="18" cy="18" r="15" fill="var(--swatch-custom-bg, #ccc)" />
      {isSelected && <polygon points="0,0 36,0 0,36" fill={color} />}
    </g>
  </svg>
);

const CustomSwatch: React.FC<SwatchProps & { color: string }> = ({
  color,
  isSelected,
  onSelect,
}) => {
  const input = useRef<HTMLInputElement>(null);
  return (
    <button
      className={classesPure('color-swatch custom-swatch', isSelected && 'selected')}
      onClick={() => input.current?.click()}
      title="Custom color"
      type="button"
    >
      <RainbowRing isSelected={isSelected} color={color} />
      <span className="swatch-plus">
        <Plus size={16} />
      </span>
      <input
        ref={input}
        type="color"
        value={color}
        onChange={event => onSelect(event.target.value)}
        style={{ position: 'absolute', opacity: 0, width: 0, height: 0, pointerEvents: 'none' }}
      />
    </button>
  );
};

const AccentColorPicker: React.FC = () => {
  const { accentColor, setAccentColor } = useTheme();
  const saveTimer = useRef<number | undefined>(undefined);
  const selected = accentColor.toLowerCase();
  const isPreset = PRESET_COLORS.some(color => color.hex.toLowerCase() === selected);

  const select = (hex: string): void => {
    const color = hex === DEFAULT_COLOR ? null : hex;
    setAccentColor(color);
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      userApi.updateAccentColor(color).catch(console.error);
    }, SAVE_DELAY_MS);
  };

  return (
    <div className="accent-color-picker">
      {PRESET_COLORS.map(color => (
        <PresetSwatch
          key={color.hex}
          color={color}
          isSelected={selected === color.hex.toLowerCase()}
          onSelect={select}
        />
      ))}
      <CustomSwatch color={accentColor} isSelected={!isPreset} onSelect={select} />
    </div>
  );
};

export default AccentColorPicker;
