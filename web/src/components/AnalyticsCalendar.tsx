import React from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { addMonths, eachDayOfInterval, endOfMonth, startOfMonth } from 'date-fns';
import { classesPure } from '../utils/classes';
import { formatDateForApiPure, formatDatePure } from '../utils/dateUtils';

export const DAYS_OF_WEEK = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

const STATUSES = [
  { status: 'COMPLETED', className: 'completed', label: 'Completed' },
  { status: 'ABANDONED', className: 'abandoned', label: 'Abandoned' },
  { status: 'IN_PROGRESS', className: 'in-progress', label: 'In Progress' },
];

const Days: React.FC<{ month: Date; statuses: Record<string, string> }> = ({ month, statuses }) => (
  <div className="calendar-grid">
    <div className="calendar-weekdays">
      {DAYS_OF_WEEK.map(day => (
        <div key={day} className="weekday">
          {day}
        </div>
      ))}
    </div>
    <div className="calendar-days">
      {Array.from({ length: startOfMonth(month).getDay() }, (_, index) => (
        <div key={index} className="calendar-day empty" />
      ))}
      {eachDayOfInterval({ start: startOfMonth(month), end: endOfMonth(month) }).map(date => {
        const day = formatDateForApiPure(date);
        const status = STATUSES.find(entry => entry.status === statuses[day]);
        return (
          <div key={day} className={classesPure('calendar-day', status?.className)}>
            <span className="day-number">{date.getDate()}</span>
            {status && <span className="day-indicator" />}
          </div>
        );
      })}
    </div>
  </div>
);

interface AnalyticsCalendarProps {
  month: Date;
  statuses: Record<string, string>;
  onMonth: (month: Date) => void;
}

const AnalyticsCalendar: React.FC<AnalyticsCalendarProps> = ({ month, statuses, onMonth }) => (
  <section className="analytics-calendar">
    <div className="calendar-header">
      <button className="btn-icon" onClick={() => onMonth(addMonths(month, -1))}>
        <ChevronLeft size={20} />
      </button>
      <h3>{formatDatePure(month, 'MMMM yyyy')}</h3>
      <button className="btn-icon" onClick={() => onMonth(addMonths(month, 1))}>
        <ChevronRight size={20} />
      </button>
      <button className="btn-secondary btn-today" onClick={() => onMonth(new Date())}>
        Today
      </button>
    </div>
    <Days month={month} statuses={statuses} />
    <div className="calendar-legend">
      {STATUSES.map(({ className, label }) => (
        <div key={className} className="legend-item">
          <span className={`legend-dot ${className}`} />
          <span>{label}</span>
        </div>
      ))}
    </div>
  </section>
);

export default AnalyticsCalendar;
