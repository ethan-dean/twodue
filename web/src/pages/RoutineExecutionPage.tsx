import React, { useEffect, type ReactNode } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { ArrowLeft, Check, Flag } from 'lucide-react';
import ErrorBanner from '../components/ErrorBanner';
import ExecutionSteps from '../components/ExecutionSteps';
import Loading from '../components/Loading';
import { useRoutines } from '../context/RoutineContext';
import { useBusy } from '../hooks/useBusy';
import type { RoutineCompletion } from '../types';

const Progress: React.FC<{ done: number; total: number }> = ({ done, total }) => (
  <div className="execution-progress">
    <div className="progress-bar">
      <div className="progress-fill" style={{ width: `${(done / total) * 100}%` }} />
    </div>
    <span className="progress-text">
      {done} of {total} steps
    </span>
  </div>
);

const AllDone: React.FC<{ execution: RoutineCompletion }> = ({ execution }) => {
  const { finishExecution } = useRoutines();
  const { isBusy, run } = useBusy();

  return (
    <div className="all-done-container">
      <div className="all-done-message">
        <Check size={48} className="done-icon" />
        <h2>All steps complete!</h2>
        <p>
          {execution.completedSteps} completed, {execution.skippedSteps} skipped
        </p>
      </div>
      <button
        className="btn-finish"
        onClick={() => run(() => finishExecution(execution))}
        disabled={isBusy}
      >
        Finish Routine
      </button>
    </div>
  );
};

const ExecutionHeader: React.FC<{ title: string; onBack: () => void; children?: ReactNode }> = ({
  title,
  onBack,
  children,
}) => (
  <header className="execution-header">
    <button className="btn-back" onClick={onBack}>
      <ArrowLeft size={20} />
    </button>
    <h1>{title}</h1>
    {children}
  </header>
);

const RoutineExecutionPage: React.FC = () => {
  const routineId = Number(useParams<{ routineId: string }>().routineId);
  const navigate = useNavigate();
  const { activeExecutions, routineDetails, abandonExecution, error, ...load } = useRoutines();
  const { loadActiveExecution, loadRoutineDetail } = load;
  const { isBusy, run } = useBusy();
  const execution = activeExecutions.get(routineId);
  const isKnown = execution !== undefined;
  const hasDetail = routineDetails.has(routineId);

  useEffect(() => {
    if (!isKnown) void loadActiveExecution(routineId);
  }, [isKnown, routineId, loadActiveExecution]);
  useEffect(() => {
    if (!hasDetail) void loadRoutineDetail(routineId);
  }, [hasDetail, routineId, loadRoutineDetail]);
  useEffect(() => {
    if (execution === null) navigate(`/routines/${routineId}`, { replace: true });
  }, [execution, routineId, navigate]);

  const back = (): void => {
    navigate(`/routines/${routineId}`);
  };

  if (!execution) {
    return (
      <div className="routine-execution-page">
        <ExecutionHeader title="Loading..." onBack={back} />
        <ErrorBanner error={error} />
        <main className="execution-content">
          <Loading text="Loading execution..." />
        </main>
      </div>
    );
  }

  const done = execution.completedSteps + execution.skippedSteps;
  return (
    <div className="routine-execution-page">
      <ExecutionHeader title={execution.routineName} onBack={back}>
        <button
          className="btn-icon btn-abandon"
          onClick={() => run(() => abandonExecution(execution))}
          disabled={isBusy}
          title="Abandon routine"
        >
          <Flag size={20} color="var(--color-danger, #e53e3e)" />
        </button>
      </ExecutionHeader>
      <ErrorBanner error={error} />
      <Progress done={done} total={execution.totalSteps} />
      <main className="execution-content">
        <ExecutionSteps execution={execution} />
        {execution.stepCompletions.every(step => step.status !== 'PENDING') && (
          <AllDone execution={execution} />
        )}
      </main>
    </div>
  );
};

export default RoutineExecutionPage;
