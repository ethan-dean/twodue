import React from 'react';
import { useSortable } from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import { useLaterLists } from '../context/LaterListContext';
import { useBusy } from '../hooks/useBusy';
import type { LaterListTodo } from '../types';
import ItemRow from './ItemRow';

const DRAGGED_OPACITY = 0.3;

interface LaterListTodoItemProps {
  todo: LaterListTodo;
  listId: number;
}

const LaterListTodoItem: React.FC<LaterListTodoItemProps> = ({ todo, listId }) => {
  const { updateTodoText, completeTodo, uncompleteTodo, deleteTodo } = useLaterLists();
  const { isBusy, run } = useBusy();
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({
    id: todo.id,
  });
  const toggle = todo.isCompleted ? uncompleteTodo : completeTodo;
  const style = {
    transform: CSS.Transform.toString(transform),
    transition,
    opacity: isDragging ? DRAGGED_OPACITY : 1,
  };

  return (
    <div ref={setNodeRef} style={style} {...attributes} {...listeners}>
      <ItemRow
        text={todo.text}
        isCompleted={todo.isCompleted}
        isBusy={isBusy}
        className="later-list-todo-item"
        onToggle={() => void run(() => toggle(listId, todo.id))}
        onSave={text => updateTodoText(listId, todo.id, text)}
        onDelete={() => void run(() => deleteTodo(listId, todo.id))}
      />
    </div>
  );
};

export default LaterListTodoItem;
