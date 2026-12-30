import React from 'react';
import { DragOverlay } from '@dnd-kit/core';
import { RecurringIndicator } from './ItemRow';

interface DragPreviewProps {
  item: { text: string; isCompleted: boolean; recurringTodoId?: number | null } | null;
}

const DragPreview: React.FC<DragPreviewProps> = ({ item }) => (
  <DragOverlay>
    {item && (
      <div className="todo-item drag-preview" style={{ cursor: 'grabbing' }}>
        <div className="todo-checkbox">
          <input type="checkbox" checked={item.isCompleted} readOnly />
        </div>
        <div className="todo-text">
          {item.text}
          {item.recurringTodoId && <RecurringIndicator />}
        </div>
        <div className="todo-actions"></div>
      </div>
    )}
  </DragOverlay>
);

export default DragPreview;
