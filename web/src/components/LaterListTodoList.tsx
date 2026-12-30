import React, { useState } from 'react';
import { DndContext, closestCenter, type DragEndEvent } from '@dnd-kit/core';
import { SortableContext, verticalListSortingStrategy } from '@dnd-kit/sortable';
import { useLaterLists } from '../context/LaterListContext';
import { useDragSensors } from '../hooks/useDragSensors';
import type { LaterListTodo } from '../types';
import { sortedPure } from '../utils/ordering';
import DragPreview from './DragPreview';
import InlineAdd from './InlineAdd';
import LaterListTodoItem from './LaterListTodoItem';

interface LaterListTodoListProps {
  listId: number;
  todos: LaterListTodo[];
}

const LaterListTodoList: React.FC<LaterListTodoListProps> = ({ listId, todos }) => {
  const { createTodo, updateTodoPosition } = useLaterLists();
  const [activeId, setActiveId] = useState<number | null>(null);
  const sensors = useDragSensors();
  const sorted = sortedPure(todos);

  const onDragEnd = ({ active, over }: DragEndEvent): void => {
    setActiveId(null);
    const index = sorted.findIndex(todo => todo.id === over?.id);
    if (index === -1 || active.id === over?.id) return;
    updateTodoPosition(listId, Number(active.id), index).catch(error =>
      console.error('The move failed:', error)
    );
  };

  return (
    <div className="later-list-todo-list">
      <DndContext
        sensors={sensors}
        collisionDetection={closestCenter}
        onDragStart={({ active }) => setActiveId(Number(active.id))}
        onDragEnd={onDragEnd}
        onDragCancel={() => setActiveId(null)}
      >
        <SortableContext items={sorted} strategy={verticalListSortingStrategy}>
          <div className="todo-list">
            {sorted.map(todo => (
              <LaterListTodoItem key={todo.id} todo={todo} listId={listId} />
            ))}
            <InlineAdd placeholder="Add an item..." onAdd={text => createTodo(listId, text)} />
          </div>
        </SortableContext>
        <DragPreview item={sorted.find(todo => todo.id === activeId) ?? null} />
      </DndContext>
    </div>
  );
};

export default LaterListTodoList;
