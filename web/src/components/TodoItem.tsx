import React, { useCallback, useRef, useState } from 'react';
import { Calendar as CalendarIcon } from 'lucide-react';
import { useTodos } from '../context/TodoContext';
import { useBusy } from '../hooks/useBusy';
import { useDismiss } from '../hooks/useDismiss';
import type { Todo } from '../types';
import { classesPure } from '../utils/classes';
import { parseDatePure } from '../utils/dateUtils';
import Calendar from './Calendar';
import ItemRow from './ItemRow';

const DELETE_QUESTION =
  'This is a recurring todo. Delete all future instances? ' +
  '(Click OK for yes, Cancel for just this one)';

const TodoItem: React.FC<{ todo: Todo }> = ({ todo }) => {
  const { updateTodoText, completeTodo, uncompleteTodo, moveTodo, deleteTodo } = useTodos();
  const { isBusy, run } = useBusy();
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const picker = useRef<HTMLDivElement>(null);
  const closePicker = useCallback((): void => setIsPickerOpen(false), []);
  useDismiss(picker, isPickerOpen, closePicker);

  const toggle = todo.isCompleted ? uncompleteTodo : completeTodo;

  const remove = (): void => {
    const deleteAllFuture = todo.recurringTodoId !== null && window.confirm(DELETE_QUESTION);
    void run(() => deleteTodo(todo, deleteAllFuture));
  };

  const move = (date: Date): void => {
    closePicker();
    void run(() => moveTodo(todo, date));
  };

  const moveButton = (
    <button
      className="btn-move"
      onClick={() => setIsPickerOpen(!isPickerOpen)}
      disabled={isBusy}
      title="Move to date"
    >
      <CalendarIcon size={16} />
    </button>
  );

  return (
    <ItemRow
      text={todo.text}
      isCompleted={todo.isCompleted}
      isRecurring={todo.recurringTodoId !== null}
      isBusy={isBusy}
      className={classesPure(todo.isRolledOver && 'rolled-over', todo.isVirtual && 'virtual')}
      onToggle={() => void run(() => toggle(todo))}
      onSave={text => updateTodoText(todo, text)}
      onDelete={remove}
      actions={moveButton}
    >
      {isPickerOpen && (
        <div ref={picker} className="todo-date-picker">
          <Calendar selected={parseDatePure(todo.assignedDate)} onSelect={move} />
        </div>
      )}
    </ItemRow>
  );
};

export default TodoItem;
