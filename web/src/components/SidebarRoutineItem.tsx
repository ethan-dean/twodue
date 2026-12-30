import React from 'react';
import { Trash2, Play } from 'lucide-react';
import { useRoutines } from '../context/RoutineContext';
import { useBusy } from '../hooks/useBusy';
import { useConfirm } from '../hooks/useConfirm';
import type { Routine } from '../types';
import { classesPure } from '../utils/classes';

interface SidebarRoutineItemProps {
  routine: Routine;
  isSelected: boolean;
  onSelect: () => void;
}

const SidebarRoutineItem: React.FC<SidebarRoutineItemProps> = ({
  routine,
  isSelected,
  onSelect,
}) => {
  const { deleteRoutine, activeExecutions } = useRoutines();
  const { isBusy, run } = useBusy();
  const { isConfirming, press } = useConfirm(() => void run(() => deleteRoutine(routine.id)));

  return (
    <div
      className={classesPure('sidebar-routine-item', isSelected && 'selected', isBusy && 'loading')}
      onClick={onSelect}
    >
      <div className="sidebar-routine-name-container">
        <span className="sidebar-routine-name">{routine.name}</span>
        {activeExecutions.get(routine.id) && (
          <Play size={12} className="sidebar-routine-active-icon" fill="currentColor" />
        )}
      </div>
      <div className="sidebar-routine-actions" onClick={event => event.stopPropagation()}>
        <button
          className={classesPure(
            'btn-sidebar-action btn-sidebar-delete',
            isConfirming && 'confirm'
          )}
          onClick={press}
          disabled={isBusy}
          title={isConfirming ? 'Click again to confirm' : 'Delete'}
        >
          <Trash2 size={14} />
        </button>
      </div>
    </div>
  );
};

export default SidebarRoutineItem;
