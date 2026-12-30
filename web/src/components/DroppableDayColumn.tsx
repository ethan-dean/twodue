import React from 'react';
import { useDroppable } from '@dnd-kit/core';
import type { Todo } from '../types';
import { classesPure } from '../utils/classes';
import { formatDateForApiPure, formatDatePure } from '../utils/dateUtils';
import { dayKeyPure, todoKeyPure } from '../utils/todoState';
import TodoList from './TodoList';

interface DroppableDayColumnProps {
  date: Date;
  todos: Todo[];
  activeKey: string | null;
  overKey: string | null;
}

const DroppableDayColumn: React.FC<DroppableDayColumnProps> = ({
  date,
  todos,
  activeKey,
  overKey,
}) => {
  const day = formatDateForApiPure(date);
  const header = useDroppable({ id: dayKeyPure('header', day) });
  const column = useDroppable({ id: dayKeyPure('column', day) });

  const keys = todos.map(todoKeyPure);
  const isOverTodo =
    activeKey !== null && overKey !== null && !keys.includes(activeKey) && keys.includes(overKey);
  const isTarget = header.isOver || column.isOver || isOverTodo;

  return (
    <div
      ref={column.setNodeRef}
      className={classesPure('day-column', isTarget && 'drop-target-active')}
    >
      <div ref={header.setNodeRef} className="day-header" style={{ minHeight: '50px' }}>
        <h3>{formatDatePure(date, 'EEE, MMM d')}</h3>
      </div>
      <TodoList todos={todos} date={date} activeKey={activeKey} />
    </div>
  );
};

export default DroppableDayColumn;
