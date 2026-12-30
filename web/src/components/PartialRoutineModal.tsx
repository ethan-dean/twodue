import React, { useEffect, useState } from 'react';
import { Check } from 'lucide-react';
import { useRoutines } from '../context/RoutineContext';
import { useBusy } from '../hooks/useBusy';
import type { PendingRoutinePrompt } from '../types';
import { sortedPure } from '../utils/ordering';
import Modal from './Modal';

interface PartialRoutineModalProps {
  prompt: PendingRoutinePrompt;
  onClose: () => void;
}

const PartialRoutineModal: React.FC<PartialRoutineModalProps> = ({ prompt, onClose }) => {
  const { quickCompleteRoutine, loadRoutineDetail, routineDetails } = useRoutines();
  const [unfinished, setUnfinished] = useState<number[]>([]);
  const { isBusy, run } = useBusy();
  const { routineId } = prompt;
  const detail = routineDetails.get(routineId);
  const steps = sortedPure(detail?.steps ?? []);

  useEffect(() => {
    if (!detail) void loadRoutineDetail(routineId);
  }, [detail, routineId, loadRoutineDetail]);

  const toggle = (stepId: number): void =>
    setUnfinished(
      unfinished.includes(stepId) ? unfinished.filter(id => id !== stepId) : [...unfinished, stepId]
    );

  const save = (): Promise<void> =>
    run(async () => {
      const finished = steps.map(step => step.id).filter(id => !unfinished.includes(id));
      await quickCompleteRoutine(routineId, finished);
      onClose();
    });

  return (
    <Modal title={`${prompt.routineName} - Mark Steps`} className="prompt-modal" onClose={onClose}>
      <div className="modal-body">
        <p className="partial-instructions">Uncheck any steps you didn't complete:</p>
        {steps.length === 0 && <div className="partial-loading">Loading steps...</div>}
        <div className="partial-steps-list">
          {steps.map(step => (
            <label key={step.id} className="partial-step-item">
              <input
                type="checkbox"
                checked={!unfinished.includes(step.id)}
                onChange={() => toggle(step.id)}
                disabled={isBusy}
              />
              <span className="partial-step-text">{step.text}</span>
            </label>
          ))}
        </div>
      </div>
      <div className="modal-footer">
        <button className="btn-secondary" onClick={onClose} disabled={isBusy}>
          Cancel
        </button>
        <button className="btn-primary" onClick={save} disabled={isBusy || steps.length === 0}>
          <Check size={16} />
          Mark Done
        </button>
      </div>
    </Modal>
  );
};

export default PartialRoutineModal;
