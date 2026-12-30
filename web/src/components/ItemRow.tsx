import React, { type ReactNode } from 'react';
import { Pencil, Repeat, Trash2 } from 'lucide-react';
import { useInlineEdit } from '../hooks/useInlineEdit';
import { classesPure } from '../utils/classes';
import InlineEditInput from './InlineEditInput';

interface ItemRowProps {
  text: string;
  isCompleted: boolean;
  isRecurring?: boolean;
  isBusy: boolean;
  className?: string;
  onToggle: () => void;
  onSave: (text: string) => Promise<void>;
  onDelete: () => void;
  actions?: ReactNode;
  children?: ReactNode;
}

export const RecurringIndicator: React.FC = () => (
  <span className="recurring-indicator">
    <Repeat size={14} />
  </span>
);

const ItemRow: React.FC<ItemRowProps> = ({ text, isCompleted, ...props }) => {
  const edit = useInlineEdit(text, props.onSave);
  const isBusy = props.isBusy || edit.isSaving;
  const className = classesPure(
    'todo-item',
    props.className,
    isCompleted && 'completed',
    isBusy && 'loading'
  );

  return (
    <div className={className}>
      <div className="todo-checkbox">
        <input type="checkbox" checked={isCompleted} onChange={props.onToggle} disabled={isBusy} />
      </div>
      {edit.isEditing ? (
        <InlineEditInput edit={edit} className="todo-edit-input" />
      ) : (
        <div className="todo-text" onDoubleClick={isCompleted ? undefined : edit.begin}>
          {text}
          {props.isRecurring && <RecurringIndicator />}
        </div>
      )}
      <div className="todo-actions">
        {!edit.isEditing && !isCompleted && (
          <button className="btn-edit" onClick={edit.begin} disabled={isBusy} title="Edit">
            <Pencil size={16} />
          </button>
        )}
        {props.actions}
        <button className="btn-delete" onClick={props.onDelete} disabled={isBusy} title="Delete">
          <Trash2 size={16} />
        </button>
      </div>
      {props.children}
    </div>
  );
};

export default ItemRow;
