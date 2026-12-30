import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Play, Clock, Check, ChevronDown } from 'lucide-react';
import { useRoutines } from '../context/RoutineContext';
import { useBusy } from '../hooks/useBusy';
import type { PendingRoutinePrompt } from '../types';
import { formatDatePure, parseTimePure } from '../utils/dateUtils';
import Modal from './Modal';
import PartialRoutineModal from './PartialRoutineModal';

const PromptInfo: React.FC<{ prompt: PendingRoutinePrompt }> = ({ prompt }) => (
  <div className="prompt-info">
    <h3>{prompt.routineName}</h3>
    <div className="prompt-meta">
      <span>{prompt.stepCount} steps</span>
      {prompt.scheduledTime && (
        <>
          <span className="separator">·</span>
          <span className="scheduled-time">
            <Clock size={14} />
            {formatDatePure(parseTimePure(prompt.scheduledTime), 'h:mm a')}
          </span>
        </>
      )}
    </div>
  </div>
);

interface DoneButtonsProps {
  isBusy: boolean;
  onDone: () => void;
  onPartial: () => void;
}

const DoneButtons: React.FC<DoneButtonsProps> = ({ isBusy, onDone, onPartial }) => {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <div className="btn-done-group">
      <button className="btn-done" onClick={onDone} disabled={isBusy}>
        <Check size={16} />
        Already Done
      </button>
      <button className="btn-done-dropdown" onClick={() => setIsOpen(!isOpen)} disabled={isBusy}>
        <ChevronDown size={14} />
      </button>
      {isOpen && (
        <>
          <div className="dropdown-backdrop" onClick={() => setIsOpen(false)} />
          <div className="btn-done-menu">
            <button className="dropdown-item" onClick={onPartial}>
              Partially Done
            </button>
          </div>
        </>
      )}
    </div>
  );
};

const RoutinePromptModal: React.FC = () => {
  const navigate = useNavigate();
  const { pendingPrompts, startRoutine, dismissPrompt, quickCompleteRoutine } = useRoutines();
  const [isOpen, setIsOpen] = useState(false);
  const [partial, setPartial] = useState<PendingRoutinePrompt | null>(null);
  const { isBusy, run } = useBusy();

  useEffect(() => setIsOpen(pendingPrompts.length > 0), [pendingPrompts]);

  const start = (routineId: number): Promise<void> =>
    run(async () => {
      await startRoutine(routineId);
      setIsOpen(false);
      navigate(`/routines/${routineId}/execute`);
    });

  if (!isOpen) return null;
  if (partial) return <PartialRoutineModal prompt={partial} onClose={() => setPartial(null)} />;

  const title = `Time for Your Routine${pendingPrompts.length > 1 ? 's' : ''}`;
  return (
    <Modal title={title} className="prompt-modal" onClose={() => setIsOpen(false)}>
      <div className="modal-body">
        <div className="prompt-list">
          {pendingPrompts.map(prompt => (
            <div key={prompt.routineId} className="prompt-item">
              <PromptInfo prompt={prompt} />
              <div className="prompt-actions">
                <button
                  className="btn-primary"
                  onClick={() => start(prompt.routineId)}
                  disabled={isBusy}
                >
                  <Play size={16} />
                  Start
                </button>
                <DoneButtons
                  isBusy={isBusy}
                  onDone={() => void run(() => quickCompleteRoutine(prompt.routineId))}
                  onPartial={() => setPartial(prompt)}
                />
                <button
                  className="btn-secondary"
                  onClick={() => void run(() => dismissPrompt(prompt.routineId))}
                  disabled={isBusy}
                >
                  Later
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    </Modal>
  );
};

export default RoutinePromptModal;
