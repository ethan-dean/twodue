import React, { useState } from 'react';
import { DndContext, closestCenter, closestCorners, type DragEndEvent } from '@dnd-kit/core';
import { useTodos } from '../context/TodoContext';
import { useDragSensors } from '../hooks/useDragSensors';
import {
  dateRangePure,
  formatDateForApiPure,
  formatDatePure,
  parseDatePure,
} from '../utils/dateUtils';
import { dropPure, findTodoPure } from '../utils/todoState';
import DragPreview from './DragPreview';
import DroppableDayColumn from './DroppableDayColumn';
import TodoList from './TodoList';

const TodoDays: React.FC = () => {
  const { todos, selectedDate, viewMode, moveTodo, updateTodoPosition } = useTodos();
  const [activeKey, setActiveKey] = useState<string | null>(null);
  const [overKey, setOverKey] = useState<string | null>(null);
  const sensors = useDragSensors();
  const isSingleDay = viewMode === 1;
  const todosOn = (date: Date) => todos.get(formatDateForApiPure(date)) ?? [];

  const endDrag = (): void => {
    setActiveKey(null);
    setOverKey(null);
  };

  const onDragEnd = ({ active, over }: DragEndEvent): void => {
    endDrag();
    const drop = over && dropPure(todos, String(active.id), String(over.id));
    if (!drop) return;
    const change =
      drop.kind === 'move'
        ? moveTodo(drop.todo, parseDatePure(drop.date))
        : updateTodoPosition(drop.todo, drop.index);
    change.catch(error => console.error('The move failed:', error));
  };

  return (
    <DndContext
      sensors={sensors}
      collisionDetection={isSingleDay ? closestCenter : closestCorners}
      onDragStart={({ active }) => setActiveKey(String(active.id))}
      onDragOver={({ over }) => setOverKey(over ? String(over.id) : null)}
      onDragEnd={onDragEnd}
      onDragCancel={endDrag}
    >
      {isSingleDay ? (
        <div className="single-day-view">
          <div className="day-header">
            <h3>{formatDatePure(selectedDate, 'EEE, MMM d')}</h3>
          </div>
          <TodoList todos={todosOn(selectedDate)} date={selectedDate} activeKey={activeKey} />
        </div>
      ) : (
        <div className="multi-day-view" data-columns={viewMode}>
          {dateRangePure(selectedDate, viewMode).map(date => (
            <DroppableDayColumn
              key={date.getTime()}
              {...{ date, activeKey, overKey }}
              todos={todosOn(date)}
            />
          ))}
        </div>
      )}
      <DragPreview item={findTodoPure(todos, activeKey)} />
    </DndContext>
  );
};

export default TodoDays;
