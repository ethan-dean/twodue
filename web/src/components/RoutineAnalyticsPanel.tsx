import React, { useEffect, useState } from 'react';
import { Award, Flame, TrendingUp } from 'lucide-react';
import { endOfMonth, startOfMonth } from 'date-fns';
import { useRoutines } from '../context/RoutineContext';
import type { RoutineAnalytics, RoutineStepAnalytics } from '../types';
import { formatDateForApiPure } from '../utils/dateUtils';
import AnalyticsCalendar from './AnalyticsCalendar';

const Statistics: React.FC<{ analytics?: RoutineAnalytics }> = ({ analytics }) => {
  const cards = [
    {
      Icon: Flame,
      className: 'streak',
      value: analytics?.currentStreak ?? 0,
      label: 'Current Streak',
    },
    { Icon: Award, className: 'best', value: analytics?.longestStreak ?? 0, label: 'Best Streak' },
    {
      Icon: TrendingUp,
      className: 'rate',
      value: `${analytics?.completionRate.toFixed(0) ?? 0}%`,
      label: 'Completion Rate',
    },
  ];
  return (
    <div className="analytics-stats">
      {cards.map(({ Icon, className, value, label }) => (
        <div key={label} className="stat-card">
          <Icon size={24} className={`stat-icon ${className}`} />
          <div className="stat-value">{value}</div>
          <div className="stat-label">{label}</div>
        </div>
      ))}
    </div>
  );
};

const StepRates: React.FC<{ steps: RoutineStepAnalytics[] }> = ({ steps }) => (
  <section className="step-analytics">
    <h3>Step Completion Rates</h3>
    <div className="step-analytics-list">
      {steps.map(step => (
        <div key={step.stepId} className="step-analytics-item">
          <div className="step-analytics-header">
            <span className="step-text">{step.stepText}</span>
            <span className="step-rate">{step.completionRate.toFixed(0)}%</span>
          </div>
          <div className="step-analytics-bar">
            <div className="bar-fill" style={{ width: `${step.completionRate}%` }} />
          </div>
          <div className="step-analytics-details">
            <span>{step.completedCount} completed</span>
            <span>{step.skippedCount} skipped</span>
          </div>
        </div>
      ))}
    </div>
  </section>
);

const SummaryItem: React.FC<{ label: string; value: number }> = ({ label, value }) => (
  <div className="summary-item">
    <span className="summary-label">{label}</span>
    <span className="summary-value">{value}</span>
  </div>
);

const RoutineAnalyticsPanel: React.FC<{ routineId: number }> = ({ routineId }) => {
  const { analytics: allAnalytics, loadAnalytics } = useRoutines();
  const [month, setMonth] = useState(() => new Date());
  const analytics = allAnalytics.get(routineId);
  const start = formatDateForApiPure(startOfMonth(month));
  const end = formatDateForApiPure(endOfMonth(month));

  useEffect(() => {
    void loadAnalytics(routineId, start, end);
  }, [routineId, start, end, loadAnalytics]);

  return (
    <div className="routine-analytics-inline">
      <Statistics analytics={analytics} />
      <AnalyticsCalendar
        month={month}
        statuses={analytics?.calendarData ?? {}}
        onMonth={setMonth}
      />
      {analytics && analytics.stepAnalytics.length > 0 && (
        <StepRates steps={analytics.stepAnalytics} />
      )}
      <section className="analytics-summary">
        <h3>Summary</h3>
        <div className="summary-stats">
          <SummaryItem label="Total Completions" value={analytics?.totalCompletions ?? 0} />
          <SummaryItem label="Total Abandoned" value={analytics?.totalAbandoned ?? 0} />
        </div>
      </section>
    </div>
  );
};

export default RoutineAnalyticsPanel;
