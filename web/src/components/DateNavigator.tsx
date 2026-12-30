import React, { useCallback, useRef, useState, type ReactNode } from 'react';
import { ChevronLeft, ChevronsLeft, ChevronRight, ChevronsRight, CalendarDays } from 'lucide-react';
import { addDays } from 'date-fns';
import { useTodos } from '../context/TodoContext';
import { useDismiss } from '../hooks/useDismiss';
import { VIEW_MODES } from '../hooks/useTodoView';
import { classesPure } from '../utils/classes';
import { currentDate, isToday } from '../utils/dateUtils';
import Calendar from './Calendar';

const NavButton: React.FC<{ title: string; days: number; children: ReactNode }> = ({
  title,
  days,
  children,
}) => {
  const { selectedDate, changeDate } = useTodos();
  return (
    <button
      onClick={() => changeDate(addDays(selectedDate, days))}
      className="btn-header-nav"
      title={title}
    >
      {children}
    </button>
  );
};

const DatePicker: React.FC = () => {
  const { selectedDate, changeDate } = useTodos();
  const [isOpen, setIsOpen] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  const close = useCallback((): void => setIsOpen(false), []);
  useDismiss(container, isOpen, close);

  const select = (date: Date): void => {
    changeDate(date);
    close();
  };

  return (
    <div className="nav-group center-group" ref={container}>
      <button
        onClick={() => setIsOpen(!isOpen)}
        className="btn-header-calendar"
        title="Pick a date"
      >
        <CalendarDays size={18} />
      </button>
      {!isToday(selectedDate) && (
        <button onClick={() => changeDate(currentDate())} className="btn-header-today">
          Today
        </button>
      )}
      {isOpen && (
        <div className="calendar-picker">
          <Calendar selected={selectedDate} onSelect={select} />
        </div>
      )}
    </div>
  );
};

const DateNavigator: React.FC = () => {
  const { viewMode, setViewMode } = useTodos();
  const range = `${viewMode} Day${viewMode > 1 ? 's' : ''}`;

  return (
    <div className="header-date-navigator">
      <div className="nav-group">
        <NavButton title={`Previous ${range}`} days={-viewMode}>
          <ChevronsLeft size={20} />
        </NavButton>
        <NavButton title="Previous Day" days={-1}>
          <ChevronLeft size={20} />
        </NavButton>
      </div>
      <DatePicker />
      <div className="nav-group">
        <NavButton title="Next Day" days={1}>
          <ChevronRight size={20} />
        </NavButton>
        <NavButton title={`Next ${range}`} days={viewMode}>
          <ChevronsRight size={20} />
        </NavButton>
      </div>
      <div className="header-view-mode">
        {VIEW_MODES.map(mode => (
          <button
            key={mode}
            onClick={() => setViewMode(mode)}
            className={classesPure('btn-header-view', viewMode === mode && 'active')}
          >
            {mode}
          </button>
        ))}
      </div>
    </div>
  );
};

export default DateNavigator;
