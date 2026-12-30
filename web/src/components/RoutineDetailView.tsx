import React, { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { BarChart2, Clock, Edit2, Play } from 'lucide-react';
import { useRoutines } from '../context/RoutineContext';
import { useBusy } from '../hooks/useBusy';
import { useInlineEdit } from '../hooks/useInlineEdit';
import type { RoutineDetail, RoutineSchedule } from '../types';
import { classesPure } from '../utils/classes';
import { DAYS_OF_WEEK } from './AnalyticsCalendar';
import EditWithButtons from './EditWithButtons';
import RoutineAnalyticsPanel from './RoutineAnalyticsPanel';
import RoutineSteps from './RoutineSteps';
import ScheduleRoutineModal from './ScheduleRoutineModal';

const scheduleSummaryPure = (schedules: RoutineSchedule[]): string => {
  if (schedules.length === 0) return 'No schedule set';
  const prompted = schedules.filter(entry => entry.promptTime !== null);
  if (prompted.length === 0) return 'No prompts scheduled';
  if (prompted.length === DAYS_OF_WEEK.length) return 'Every day';
  return prompted.map(entry => DAYS_OF_WEEK[entry.dayOfWeek]).join(', ');
};

const RoutineName: React.FC<{ routine: RoutineDetail }> = ({ routine }) => {
  const { updateRoutineName } = useRoutines();
  const edit = useInlineEdit(routine.name, name => updateRoutineName(routine.id, name.trim()));

  if (edit.isEditing) {
    return <EditWithButtons edit={edit} className="routine-name-edit" iconSize={18} />;
  }
  return (
    <div className="routine-name-display" onClick={edit.begin}>
      <h2>{routine.name}</h2>
      <Edit2 size={16} className="edit-icon" />
    </div>
  );
};

const StartButton: React.FC<{ routine: RoutineDetail }> = ({ routine }) => {
  const navigate = useNavigate();
  const { activeExecutions, startRoutine } = useRoutines();
  const { isBusy, run } = useBusy();
  const isActive = Boolean(activeExecutions.get(routine.id));

  const start = (): Promise<void> =>
    run(async () => {
      if (!isActive) await startRoutine(routine.id);
      navigate(`/routines/${routine.id}/execute`);
    });

  return (
    <button
      className="btn-primary"
      onClick={start}
      disabled={isBusy || (!isActive && routine.steps.length === 0)}
    >
      <Play size={18} fill={isActive ? 'currentColor' : 'none'} />
      {isActive ? 'Continue' : 'Start'}
    </button>
  );
};

const RoutineScheduleSection: React.FC<{ routine: RoutineDetail }> = ({ routine }) => {
  const { setSchedules } = useRoutines();
  const [isOpen, setIsOpen] = useState(false);

  return (
    <section className="routine-schedule-section">
      <div className="section-header">
        <h3>Schedule</h3>
        <button
          className="btn-secondary"
          onClick={() => setIsOpen(true)}
          style={{ display: 'flex', alignItems: 'center', gap: '0.5rem' }}
        >
          <Clock size={16} />
          Edit Schedule
        </button>
      </div>
      <p className="schedule-summary">{scheduleSummaryPure(routine.schedules)}</p>
      {isOpen && (
        <ScheduleRoutineModal
          schedules={routine.schedules}
          onClose={() => setIsOpen(false)}
          onSave={schedules => setSchedules(routine.id, schedules)}
        />
      )}
    </section>
  );
};

const RoutineDetailView: React.FC<{ routine: RoutineDetail }> = ({ routine }) => {
  const [isAnalyticsOpen, setIsAnalyticsOpen] = useState(false);

  return (
    <div className="routine-detail-container">
      <div className="routine-detail-header-inline">
        <RoutineName routine={routine} />
        <div className="routine-detail-actions">
          <button
            className={classesPure('btn-analytics-toggle', isAnalyticsOpen && 'active')}
            onClick={() => setIsAnalyticsOpen(!isAnalyticsOpen)}
            title="Toggle analytics"
          >
            <BarChart2 size={18} />
          </button>
          <StartButton routine={routine} />
        </div>
      </div>
      {isAnalyticsOpen && <RoutineAnalyticsPanel routineId={routine.id} />}
      <RoutineScheduleSection routine={routine} />
      <RoutineSteps routine={routine} />
    </div>
  );
};

export default RoutineDetailView;
