import React, { useEffect, useRef } from 'react';
import { addDays, isSameDay } from 'date-fns';
import { useTodos } from '../context/TodoContext';
import { classesPure } from '../utils/classes';
import { currentDate, formatDatePure, isToday } from '../utils/dateUtils';

const DAYS_EACH_SIDE = 30;

const datesAroundPure = (center: Date): Date[] =>
  Array.from({ length: DAYS_EACH_SIDE * 2 + 1 }, (_, index) =>
    addDays(center, index - DAYS_EACH_SIDE)
  );

const scrollToSelected = (container: HTMLElement): void => {
  const selected = container.querySelector<HTMLElement>('.date-item.selected');
  if (!selected) return;
  const left = selected.offsetLeft - container.offsetWidth / 2 + selected.offsetWidth / 2;
  container.scrollTo({ left, behavior: 'smooth' });
};

const MobileDateCarousel: React.FC = () => {
  const { selectedDate, changeDate, moveTodo, todoInMoveMode, setTodoInMoveMode } = useTodos();
  const container = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (container.current) scrollToSelected(container.current);
  }, [selectedDate]);

  const select = (date: Date): void => {
    if (!todoInMoveMode) {
      changeDate(date);
      return;
    }
    setTodoInMoveMode(null);
    moveTodo(todoInMoveMode, date).catch(error => console.error('The move failed:', error));
  };

  const dateClasses = (date: Date): string =>
    classesPure(
      'date-item',
      isSameDay(date, selectedDate) && 'selected',
      isToday(date) && 'today',
      todoInMoveMode !== null && 'move-mode'
    );

  return (
    <div className="mobile-date-carousel">
      <div className="carousel-header">
        <h2 className="carousel-title">{formatDatePure(selectedDate, 'MMMM yyyy')}</h2>
        {!isToday(selectedDate) && !todoInMoveMode && (
          <button onClick={() => changeDate(currentDate())} className="btn-today-mobile">
            Today
          </button>
        )}
      </div>
      <div className="carousel-scroll-container" ref={container}>
        {datesAroundPure(selectedDate).map((date, index) => (
          <button key={index} className={dateClasses(date)} onClick={() => select(date)}>
            <div className="date-day">{formatDatePure(date, 'EEE')}</div>
            <div className="date-number">{date.getDate()}</div>
          </button>
        ))}
      </div>
    </div>
  );
};

export default MobileDateCarousel;
