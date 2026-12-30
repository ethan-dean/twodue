import React, { Fragment } from 'react';
import { SortableContext, useSortable, verticalListSortingStrategy } from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import { useTodos } from '../context/TodoContext';
import { useLongPress } from '../hooks/useLongPress';
import type { Todo } from '../types';
import { classesPure } from '../utils/classes';
import { isSameTodoPure, todoKeyPure } from '../utils/todoState';
import TodoItem from './TodoItem';

const VIBRATION_MS = 50;

const SortableTodo: React.FC<{ todo: Todo; isActive: boolean }> = ({ todo, isActive }) => {
  const { todoInMoveMode, setTodoInMoveMode } = useTodos();
  const isInMoveMode = isSameTodoPure(todoInMoveMode, todo);
  const { attributes, listeners, setNodeRef, transform, transition } = useSortable({
    id: todoKeyPure(todo),
    disabled: todoInMoveMode !== null,
  });
  const { touch, consume } = useLongPress(() => {
    setTodoInMoveMode(todo);
    navigator.vibrate?.(VIBRATION_MS);
  });

  const onClick = (): void => {
    if (!consume() && isInMoveMode) setTodoInMoveMode(null);
  };

  return (
    <div {...touch} onClick={onClick} className={isInMoveMode ? 'todo-in-move-mode' : ''}>
      <div
        ref={setNodeRef}
        style={{ transform: CSS.Transform.toString(transform), transition }}
        className={classesPure('sortable-todo-wrapper', isActive && 'todo-placeholder')}
        {...attributes}
        {...listeners}
      >
        <TodoItem todo={todo} />
      </div>
    </div>
  );
};

const ReorderTarget: React.FC<{ isHidden: boolean; onSelect: () => void }> = ({
  isHidden,
  onSelect,
}) =>
  isHidden ? (
    <div className="reorder-target hidden" />
  ) : (
    <div className="reorder-target" onClick={onSelect}>
      <div className="reorder-button" />
      <div className="reorder-line" />
    </div>
  );

interface TodoSectionProps {
  todos: Todo[];
  indexFirst: number;
  activeKey: string | null;
}

const TodoSection: React.FC<TodoSectionProps> = ({ todos, indexFirst, activeKey }) => {
  const { todoInMoveMode, setTodoInMoveMode, updateTodoPosition } = useTodos();
  const from = todos.findIndex(todo => isSameTodoPure(todo, todoInMoveMode));

  const moveTo = (gap: number): void => {
    const index = indexFirst + (gap > from ? gap - 1 : gap);
    setTodoInMoveMode(null);
    updateTodoPosition(todos[from], index).catch(error => console.error('The move failed:', error));
  };

  const target = (gap: number) =>
    from !== -1 && (
      <ReorderTarget isHidden={gap === from || gap === from + 1} onSelect={() => moveTo(gap)} />
    );

  return (
    <SortableContext items={todos.map(todoKeyPure)} strategy={verticalListSortingStrategy}>
      {target(0)}
      {todos.map((todo, index) => {
        const key = todoKeyPure(todo);
        return (
          <Fragment key={key}>
            <SortableTodo todo={todo} isActive={key === activeKey} />
            {target(index + 1)}
          </Fragment>
        );
      })}
    </SortableContext>
  );
};

export default TodoSection;
