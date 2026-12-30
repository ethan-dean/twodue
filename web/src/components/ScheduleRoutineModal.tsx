import React, { useState } from 'react';
import { useSubmit } from '../hooks/useSubmit';
import type { RoutineSchedule, ScheduleEntry } from '../types';
import Modal from './Modal';

const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const DEFAULT_TIME = '08:00';

type Times = Map<number, string | null>;

interface ScheduleRoutineModalProps {
  schedules: RoutineSchedule[];
  onClose: () => void;
  onSave: (schedules: ScheduleEntry[]) => Promise<void>;
}

const toggledPure = (times: Times, day: number): Times => {
  const next = new Map(times);
  if (!next.delete(day)) next.set(day, `${DEFAULT_TIME}:00`);
  return next;
};

const ScheduleDay: React.FC<{
  label: string;
  time: string | null | undefined;
  onToggle: () => void;
  onTime: (time: string | null) => void;
}> = ({ label, time, onToggle, onTime }) => (
  <div className="schedule-day-row">
    <label className="schedule-day-toggle">
      <input type="checkbox" checked={time !== undefined} onChange={onToggle} />
      <span className="day-label">{label}</span>
    </label>
    {time !== undefined && (
      <input
        type="time"
        value={time?.slice(0, DEFAULT_TIME.length) ?? DEFAULT_TIME}
        onChange={event => onTime(event.target.value ? `${event.target.value}:00` : null)}
        className="schedule-time-input"
      />
    )}
  </div>
);

const ScheduleRoutineModal: React.FC<ScheduleRoutineModalProps> = props => {
  const [times, setTimes] = useState<Times>(
    () => new Map(props.schedules.map(entry => [entry.dayOfWeek, entry.promptTime]))
  );
  const { isSubmitting, error, submit } = useSubmit();

  const save = (): Promise<void> =>
    submit(async () => {
      await props.onSave([...times].map(([dayOfWeek, promptTime]) => ({ dayOfWeek, promptTime })));
      props.onClose();
    });

  return (
    <Modal title="Schedule Routine" className="schedule-modal" onClose={props.onClose}>
      <div className="modal-body">
        {error && <div className="error-message">{error}</div>}
        <p className="schedule-description">
          Select which days you want to be prompted to do this routine, and optionally set a
          specific time.
        </p>
        <div className="schedule-days">
          {DAYS.map((label, day) => (
            <ScheduleDay
              key={label}
              label={label}
              time={times.get(day)}
              onToggle={() => setTimes(toggledPure(times, day))}
              onTime={time => setTimes(new Map(times).set(day, time))}
            />
          ))}
        </div>
      </div>
      <div className="modal-footer">
        <button type="button" className="btn-secondary" onClick={props.onClose}>
          Cancel
        </button>
        <button className="btn-primary" onClick={save} disabled={isSubmitting}>
          {isSubmitting ? 'Saving...' : 'Save Schedule'}
        </button>
      </div>
    </Modal>
  );
};

export default ScheduleRoutineModal;
