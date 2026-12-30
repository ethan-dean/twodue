import React, { useState } from 'react';
import { Check, SkipForward } from 'lucide-react';
import { useRoutines } from '../context/RoutineContext';
import { useBusy } from '../hooks/useBusy';
import type { StepAction } from '../hooks/useExecutionChanges';
import type { RoutineCompletion } from '../types';
import { classesPure } from '../utils/classes';
import StepNotes, { type NotesClasses } from './StepNotes';

const NOTES_CLASSES: NotesClasses = {
  edit: 'notes-edit-section',
  textarea: 'notes-textarea',
  actions: 'notes-edit-actions',
  button: '',
  display: 'notes-display-section',
  notes: 'current-step-notes',
};

interface CurrentStepProps {
  execution: RoutineCompletion;
  index: number;
  isEditing: boolean;
  onEditing: (isEditing: boolean) => void;
  onDone: () => void;
}

const CurrentStep: React.FC<CurrentStepProps> = props => {
  const { execution, index, isEditing } = props;
  const { completeStep, updateStepNotes, routineDetails } = useRoutines();
  const { isBusy, run } = useBusy();
  const step = execution.stepCompletions[index];
  const detail = routineDetails.get(execution.routineId);
  const notes = detail
    ? (detail.steps.find(entry => entry.id === step.stepId)?.notes ?? null)
    : step.stepNotes;

  const finish = (action: StepAction): Promise<void> =>
    run(async () => {
      await completeStep(execution, step.stepId, action);
      props.onDone();
    });

  return (
    <div className="current-step-container">
      <div className="current-step-number">
        Step {index + 1} of {execution.totalSteps}
      </div>
      <div className="current-step">
        <h2 className="current-step-text">{step.stepText}</h2>
        <StepNotes
          key={step.stepId}
          notes={notes}
          classes={NOTES_CLASSES}
          placeholder="Add notes for this step..."
          rows={3}
          iconSize={16}
          onSave={text => updateStepNotes(execution.routineId, step.stepId, text)}
          onEditing={props.onEditing}
        />
      </div>
      <div className="current-step-actions">
        <button
          className="btn-complete"
          onClick={() => finish('complete')}
          disabled={isBusy || isEditing}
        >
          <Check size={24} />
          Complete
        </button>
        <button className="btn-skip" onClick={() => finish('skip')} disabled={isBusy || isEditing}>
          <SkipForward size={24} />
          Skip
        </button>
      </div>
    </div>
  );
};

interface StepListProps {
  execution: RoutineCompletion;
  selectedIndex: number;
  onSelect: (index: number) => void;
}

const StepList: React.FC<StepListProps> = ({ execution, selectedIndex, onSelect }) => (
  <div className="execution-steps-list">
    {execution.stepCompletions.map((step, index) => (
      <div
        key={step.id}
        className={classesPure(
          'execution-step-item',
          step.status.toLowerCase(),
          index === selectedIndex && 'selected'
        )}
        onClick={() => onSelect(index)}
      >
        <span className="step-status-icon">
          {step.status === 'COMPLETED' && <Check size={16} />}
          {step.status === 'SKIPPED' && <SkipForward size={16} />}
          {step.status === 'PENDING' && <span className="step-number">{index + 1}</span>}
        </span>
        <span className="step-text">{step.stepText}</span>
      </div>
    ))}
  </div>
);

const ExecutionSteps: React.FC<{ execution: RoutineCompletion }> = ({ execution }) => {
  const [chosenIndex, setChosenIndex] = useState<number | null>(null);
  const [isEditing, setIsEditing] = useState(false);
  const pendingIndex = execution.stepCompletions.findIndex(step => step.status === 'PENDING');
  const index = chosenIndex ?? pendingIndex;

  return (
    <>
      {index !== -1 && (
        <CurrentStep
          execution={execution}
          index={index}
          isEditing={isEditing}
          onEditing={setIsEditing}
          onDone={() => setChosenIndex(null)}
        />
      )}
      <StepList
        execution={execution}
        selectedIndex={index}
        onSelect={next => !isEditing && setChosenIndex(next)}
      />
    </>
  );
};

export default ExecutionSteps;
