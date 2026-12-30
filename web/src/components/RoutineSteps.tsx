import React, { useState } from 'react';
import { GripVertical, Plus, Trash2 } from 'lucide-react';
import { useRoutines } from '../context/RoutineContext';
import { useBusy } from '../hooks/useBusy';
import { useConfirm } from '../hooks/useConfirm';
import { useInlineEdit } from '../hooks/useInlineEdit';
import type { RoutineDetail, RoutineStep } from '../types';
import { classesPure } from '../utils/classes';
import { sortedPure } from '../utils/ordering';
import EditWithButtons from './EditWithButtons';
import StepNotes, { type NotesClasses } from './StepNotes';

const NOTES_CLASSES: NotesClasses = {
  edit: 'step-notes-edit',
  actions: 'step-notes-actions',
  button: 'btn-sm',
  display: 'step-notes-display',
  notes: 'step-notes',
};

interface StepItemProps {
  routineId: number;
  step: RoutineStep;
  index: number;
  isDragged: boolean;
  onDragStart: () => void;
  onDragEnd: () => void;
  onDrop: () => void;
}

const StepItem: React.FC<StepItemProps> = ({ routineId, step, index, isDragged, ...drag }) => {
  const { updateStepText, updateStepNotes, deleteStep } = useRoutines();
  const { isBusy, run } = useBusy();
  const edit = useInlineEdit(step.text, text => updateStepText(routineId, step.id, text.trim()));
  const { isConfirming, press } = useConfirm(() => void run(() => deleteStep(routineId, step.id)));

  return (
    <div
      className={classesPure('routine-step-item', isDragged && 'dragging')}
      draggable
      {...drag}
      onDragOver={event => event.preventDefault()}
    >
      <div className="step-drag-handle">
        <GripVertical size={16} />
      </div>
      <span className="step-number">{index + 1}</span>
      <div className="step-content">
        {edit.isEditing ? (
          <EditWithButtons edit={edit} className="step-edit" iconSize={16} />
        ) : (
          <span className="step-text" onClick={edit.begin}>
            {step.text}
          </span>
        )}
        <StepNotes
          notes={step.notes}
          classes={NOTES_CLASSES}
          placeholder="Add notes..."
          rows={2}
          iconSize={14}
          onSave={notes => updateStepNotes(routineId, step.id, notes)}
        />
      </div>
      <button
        className={classesPure('btn-icon btn-delete-step', isConfirming && 'confirm')}
        onClick={press}
        disabled={isBusy}
        title={isConfirming ? 'Click again to confirm' : 'Delete step'}
      >
        <Trash2 size={16} />
      </button>
    </div>
  );
};

const AddStep: React.FC<{ routineId: number }> = ({ routineId }) => {
  const { createStep } = useRoutines();
  const [text, setText] = useState('');
  const { isBusy, run } = useBusy();

  const add = (): Promise<void> =>
    run(async () => {
      if (!text.trim()) return;
      await createStep(routineId, text.trim());
      setText('');
    });

  return (
    <div className="add-step-form">
      <input
        type="text"
        value={text}
        onChange={event => setText(event.target.value)}
        onKeyDown={event => event.key === 'Enter' && void add()}
        placeholder="Add a step..."
      />
      <button className="btn-primary" onClick={add} disabled={isBusy || !text.trim()}>
        <Plus size={18} />
        Add
      </button>
    </div>
  );
};

const RoutineSteps: React.FC<{ routine: RoutineDetail }> = ({ routine }) => {
  const { updateStepPosition } = useRoutines();
  const [draggedId, setDraggedId] = useState<number | null>(null);

  const drop = (targetId: number, index: number): void => {
    setDraggedId(null);
    if (draggedId === null || draggedId === targetId) return;
    updateStepPosition(routine.id, draggedId, index).catch(error =>
      console.error('The move failed:', error)
    );
  };

  return (
    <section className="routine-steps-section">
      <div className="section-header">
        <h3>Steps</h3>
      </div>
      <div className="routine-steps-list">
        {sortedPure(routine.steps).map((step, index) => (
          <StepItem
            key={step.id}
            routineId={routine.id}
            step={step}
            index={index}
            isDragged={draggedId === step.id}
            onDragStart={() => setDraggedId(step.id)}
            onDragEnd={() => setDraggedId(null)}
            onDrop={() => drop(step.id, index)}
          />
        ))}
      </div>
      <AddStep routineId={routine.id} />
    </section>
  );
};

export default RoutineSteps;
