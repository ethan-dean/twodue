import React, { useCallback, useRef, useState } from 'react';
import { Check, ChevronDown, Search } from 'lucide-react';
import { useDismiss } from '../hooks/useDismiss';
import { classesPure } from '../utils/classes';

const POPULAR_TIMEZONES = [
  'America/New_York',
  'America/Chicago',
  'America/Denver',
  'America/Los_Angeles',
  'America/Anchorage',
  'Pacific/Honolulu',
  'Europe/London',
  'Europe/Paris',
  'Europe/Berlin',
  'Asia/Tokyo',
  'Asia/Shanghai',
  'Asia/Kolkata',
  'Australia/Sydney',
  'Pacific/Auckland',
];

const DETECTED_TIMEZONE = Intl.DateTimeFormat().resolvedOptions().timeZone;

const labelPure = (timezone: string): string => timezone.replaceAll('_', ' ');

const matchingPure = (timezones: string[], search: string): string[] =>
  timezones.filter(timezone =>
    labelPure(timezone).toLowerCase().includes(labelPure(search).toLowerCase().trim())
  );

interface TimezoneSelectorProps {
  value: string;
  onChange: (timezone: string) => void;
}

const TimezoneDropdown: React.FC<TimezoneSelectorProps> = ({ value, onChange }) => {
  const [search, setSearch] = useState('');
  const isSearching = search.trim() !== '';
  const matching = isSearching ? matchingPure(Intl.supportedValuesOf('timeZone'), search) : [];
  const popular = POPULAR_TIMEZONES.filter(timezone => timezone !== DETECTED_TIMEZONE);

  const option = (timezone: string) => (
    <button
      key={timezone}
      className={classesPure('timezone-option', value === timezone && 'selected')}
      onClick={() => onChange(timezone)}
      type="button"
    >
      <span>{labelPure(timezone)}</span>
      {value === timezone && <Check size={14} />}
    </button>
  );

  return (
    <div className="timezone-dropdown">
      <div className="timezone-search">
        <Search size={14} />
        <input
          type="text"
          placeholder="Search timezones..."
          value={search}
          onChange={event => setSearch(event.target.value)}
          autoFocus
        />
      </div>
      <div className="timezone-list">
        {isSearching ? (
          matching.map(option)
        ) : (
          <>
            <div className="timezone-section-label">Detected</div>
            {option(DETECTED_TIMEZONE)}
            <div className="timezone-section-label">Popular</div>
            {popular.map(option)}
          </>
        )}
        {isSearching && matching.length === 0 && (
          <div className="timezone-empty">No timezones found</div>
        )}
      </div>
    </div>
  );
};

const TimezoneSelector: React.FC<TimezoneSelectorProps> = ({ value, onChange }) => {
  const [isOpen, setIsOpen] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  const close = useCallback((): void => setIsOpen(false), []);
  useDismiss(container, isOpen, close);

  const select = (timezone: string): void => {
    onChange(timezone);
    close();
  };

  return (
    <div className="timezone-selector" ref={container}>
      <button
        className="timezone-trigger btn-secondary"
        onClick={() => setIsOpen(!isOpen)}
        type="button"
      >
        <span>{labelPure(value)}</span>
        <ChevronDown size={16} />
      </button>
      {isOpen && <TimezoneDropdown value={value} onChange={select} />}
    </div>
  );
};

export default TimezoneSelector;
