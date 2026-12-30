import React from 'react';
import { Pencil, Trash2 } from 'lucide-react';
import { useLaterLists } from '../context/LaterListContext';
import { useBusy } from '../hooks/useBusy';
import { useInlineEdit } from '../hooks/useInlineEdit';
import type { LaterList } from '../types';
import { classesPure } from '../utils/classes';
import InlineEditInput from './InlineEditInput';

interface SidebarListItemProps {
  list: LaterList;
  isSelected: boolean;
  onSelect: () => void;
}

const SidebarListItem: React.FC<SidebarListItemProps> = ({ list, isSelected, onSelect }) => {
  const { updateListName, deleteList } = useLaterLists();
  const { isBusy, run } = useBusy();
  const edit = useInlineEdit(list.listName, name => updateListName(list.id, name));
  const isDisabled = isBusy || edit.isSaving;

  const remove = (): void => {
    const question = `Delete "${list.listName}"? This will delete all todos in this list.`;
    if (window.confirm(question)) void run(() => deleteList(list.id));
  };

  return (
    <div
      className={classesPure(
        'sidebar-list-item',
        isSelected && 'selected',
        isDisabled && 'loading'
      )}
      onClick={edit.isEditing ? undefined : onSelect}
    >
      {edit.isEditing ? (
        <InlineEditInput edit={edit} className="sidebar-list-edit-input" />
      ) : (
        <span className="sidebar-list-name">{list.listName}</span>
      )}
      <div className="sidebar-list-actions" onClick={event => event.stopPropagation()}>
        {!edit.isEditing && (
          <button
            className="btn-sidebar-action"
            onClick={edit.begin}
            disabled={isDisabled}
            title="Rename"
          >
            <Pencil size={14} />
          </button>
        )}
        <button
          className="btn-sidebar-action btn-sidebar-delete"
          onClick={remove}
          disabled={isDisabled}
          title="Delete"
        >
          <Trash2 size={14} />
        </button>
      </div>
    </div>
  );
};

export default SidebarListItem;
