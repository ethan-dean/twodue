import React, { useState } from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { addMonths, isSameDay, isSameMonth } from 'date-fns';
import { classesPure } from '../utils/classes';
import { calendarDaysPure, formatDatePure, isToday } from '../utils/dateUtils';

const WEEKDAY_LABELS = ['S', 'M', 'T', 'W', 'T', 'F', 'S'];

interface CalendarProps {
  selected: Date;
  onSelect: (date: Date) => void;
}

const Calendar: React.FC<CalendarProps> = ({ selected, onSelect }) => {
  const [month, setMonth] = useState(selected);

  const dayClasses = (day: Date): string =>
    classesPure(
      'calendar-day',
      !isSameMonth(day, month) && 'calendar-day-outside',
      isToday(day) && 'calendar-day-today',
      isSameDay(day, selected) && 'calendar-day-selected'
    );

  return (
    <>
      <div className="calendar-header">
        <button
          className="calendar-nav-btn"
          onClick={() => setMonth(addMonths(month, -1))}
          title="Previous month"
        >
          <ChevronLeft size={16} />
        </button>
        <span className="calendar-month-label">{formatDatePure(month, 'MMMM yyyy')}</span>
        <button
          className="calendar-nav-btn"
          onClick={() => setMonth(addMonths(month, 1))}
          title="Next month"
        >
          <ChevronRight size={16} />
        </button>
      </div>
      <div className="calendar-weekdays">
        {WEEKDAY_LABELS.map((label, index) => (
          <span key={index} className="calendar-weekday">
            {label}
          </span>
        ))}
      </div>
      <div className="calendar-grid">
        {calendarDaysPure(month).map(day => (
          <button key={day.getTime()} className={dayClasses(day)} onClick={() => onSelect(day)}>
            {day.getDate()}
          </button>
        ))}
      </div>
    </>
  );
};

export default Calendar;
