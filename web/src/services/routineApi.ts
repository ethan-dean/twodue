import { request } from './api';
import type {
  Routine,
  RoutineDetail,
  RoutineStep,
  RoutineSchedule,
  RoutineCompletion,
  RoutineStepCompletion,
  RoutineAnalytics,
  RoutineHistory,
  PendingRoutinePrompt,
  ScheduleEntry,
} from '../types';

const STEP_COMPLETION_FIELDS = 'id stepId stepText stepNotes stepPosition status completedAt';
const HISTORY_FIELDS = `
  id date startedAt completedAt status totalSteps completedSteps skippedSteps
`;
const COMPLETION_FIELDS = `${HISTORY_FIELDS} routineId routineName`;

export const routineApi = {
  getAllRoutines(): Promise<Routine[]> {
    return request(
      'routines',
      `
      query {
        routines {
          id name stepCount
        }
      }
    `
    );
  },

  getRoutineDetail(id: number): Promise<RoutineDetail> {
    return request(
      'routine',
      `
      query ($id: Int!) {
        routine(id: $id) {
          id name
          steps {
            id text notes position
          }
          schedules {
            id dayOfWeek promptTime
          }
        }
      }
    `,
      { id }
    );
  },

  createRoutine(name: string): Promise<Routine> {
    return request(
      'createRoutine',
      `
      mutation ($name: String!) {
        createRoutine(name: $name) {
          id name stepCount
        }
      }
    `,
      { name }
    );
  },

  updateRoutineName(id: number, name: string): Promise<Routine> {
    return request(
      'updateRoutineName',
      `
      mutation ($id: Int!, $name: String!) {
        updateRoutineName(id: $id, name: $name) {
          id name stepCount
        }
      }
    `,
      { id, name }
    );
  },

  deleteRoutine(id: number): Promise<{ message: string }> {
    return request(
      'deleteRoutine',
      `
      mutation ($id: Int!) {
        deleteRoutine(id: $id) {
          message
        }
      }
    `,
      {
        id,
      }
    );
  },

  createStep(routineId: number, text: string, notes?: string): Promise<RoutineStep> {
    return request(
      'createRoutineStep',
      `
      mutation ($routineId: Int!, $text: String!, $notes: String) {
        createRoutineStep(routineId: $routineId, text: $text, notes: $notes) {
          id text notes position
        }
      }
    `,
      { routineId, text, notes }
    );
  },

  updateStepText(routineId: number, stepId: number, text: string): Promise<RoutineStep> {
    return request(
      'updateRoutineStepText',
      `
      mutation ($routineId: Int!, $stepId: Int!, $text: String!) {
        updateRoutineStepText(routineId: $routineId, stepId: $stepId, text: $text) {
          id text notes position
        }
      }
    `,
      { routineId, stepId, text }
    );
  },

  updateStepNotes(routineId: number, stepId: number, notes: string | null): Promise<RoutineStep> {
    return request(
      'updateRoutineStepNotes',
      `
      mutation ($routineId: Int!, $stepId: Int!, $notes: String) {
        updateRoutineStepNotes(routineId: $routineId, stepId: $stepId, notes: $notes) {
          id text notes position
        }
      }
    `,
      { routineId, stepId, notes }
    );
  },

  updateStepPosition(routineId: number, stepId: number, position: number): Promise<RoutineStep> {
    return request(
      'updateRoutineStepPosition',
      `
      mutation ($routineId: Int!, $stepId: Int!, $position: Int!) {
        updateRoutineStepPosition(routineId: $routineId, stepId: $stepId, position: $position) {
          id text notes position
        }
      }
    `,
      { routineId, stepId, position }
    );
  },

  deleteStep(routineId: number, stepId: number): Promise<{ message: string }> {
    return request(
      'deleteRoutineStep',
      `
      mutation ($routineId: Int!, $stepId: Int!) {
        deleteRoutineStep(routineId: $routineId, stepId: $stepId) {
          message
        }
      }
    `,
      { routineId, stepId }
    );
  },

  setSchedules(routineId: number, schedules: ScheduleEntry[]): Promise<RoutineSchedule[]> {
    return request(
      'setRoutineSchedules',
      `
      mutation ($routineId: Int!, $schedules: [RoutineScheduleInput!]) {
        setRoutineSchedules(routineId: $routineId, schedules: $schedules) {
          id dayOfWeek promptTime
        }
      }
    `,
      { routineId, schedules }
    );
  },

  getPendingPrompts(): Promise<PendingRoutinePrompt[]> {
    return request(
      'pendingRoutinePrompts',
      `
      query {
        pendingRoutinePrompts {
          routineId routineName stepCount scheduledTime
        }
      }
    `
    );
  },

  dismissPrompt(routineId: number): Promise<{ message: string }> {
    return request(
      'dismissRoutinePrompt',
      `
      mutation ($routineId: Int!) {
        dismissRoutinePrompt(routineId: $routineId) {
          message
        }
      }
    `,
      { routineId }
    );
  },

  quickCompleteRoutine(routineId: number, completedStepIds?: number[]): Promise<RoutineCompletion> {
    return request(
      'quickCompleteRoutine',
      `
      mutation ($routineId: Int!, $completedStepIds: [Int!]) {
        quickCompleteRoutine(routineId: $routineId, completedStepIds: $completedStepIds) {
          ${COMPLETION_FIELDS}
          stepCompletions {
            ${STEP_COMPLETION_FIELDS}
          }
        }
      }
    `,
      { routineId, completedStepIds }
    );
  },

  startRoutine(routineId: number): Promise<RoutineCompletion> {
    return request(
      'startRoutine',
      `
      mutation ($routineId: Int!) {
        startRoutine(routineId: $routineId) {
          ${COMPLETION_FIELDS}
          stepCompletions {
            ${STEP_COMPLETION_FIELDS}
          }
        }
      }
    `,
      { routineId }
    );
  },

  getActiveExecution(routineId: number): Promise<RoutineCompletion | null> {
    return request(
      'activeRoutineExecution',
      `
      query ($routineId: Int!) {
        activeRoutineExecution(routineId: $routineId) {
          ${COMPLETION_FIELDS}
          stepCompletions {
            ${STEP_COMPLETION_FIELDS}
          }
        }
      }
    `,
      { routineId }
    );
  },

  completeStep(
    completionId: number,
    stepId: number,
    action: 'complete' | 'skip'
  ): Promise<RoutineStepCompletion> {
    return request(
      'completeRoutineStep',
      `
      mutation ($completionId: Int!, $stepId: Int!, $action: String!) {
        completeRoutineStep(completionId: $completionId, stepId: $stepId, action: $action) {
          ${STEP_COMPLETION_FIELDS}
        }
      }
    `,
      { completionId, stepId, action }
    );
  },

  finishExecution(completionId: number): Promise<RoutineCompletion> {
    return request(
      'finishRoutineExecution',
      `
      mutation ($completionId: Int!) {
        finishRoutineExecution(completionId: $completionId) {
          ${COMPLETION_FIELDS}
          stepCompletions {
            ${STEP_COMPLETION_FIELDS}
          }
        }
      }
    `,
      { completionId }
    );
  },

  abandonExecution(completionId: number): Promise<RoutineCompletion> {
    return request(
      'abandonRoutineExecution',
      `
      mutation ($completionId: Int!) {
        abandonRoutineExecution(completionId: $completionId) {
          ${COMPLETION_FIELDS}
          stepCompletions {
            ${STEP_COMPLETION_FIELDS}
          }
        }
      }
    `,
      { completionId }
    );
  },

  getAnalytics(routineId: number, startDate: string, endDate: string): Promise<RoutineAnalytics> {
    return request(
      'routineAnalytics',
      `
      query ($routineId: Int!, $startDate: Date!, $endDate: Date!) {
        routineAnalytics(routineId: $routineId, startDate: $startDate, endDate: $endDate) {
          routineId routineName calendarData currentStreak longestStreak completionRate
          totalCompletions totalAbandoned
          stepAnalytics {
            stepId stepText completedCount skippedCount completionRate
          }
        }
      }
    `,
      { routineId, startDate, endDate }
    );
  },

  getHistory(routineId: number, startDate: string, endDate: string): Promise<RoutineHistory[]> {
    return request(
      'routineHistory',
      `
      query ($routineId: Int!, $startDate: Date!, $endDate: Date!) {
        routineHistory(routineId: $routineId, startDate: $startDate, endDate: $endDate) {
          ${HISTORY_FIELDS}
        }
      }
    `,
      { routineId, startDate, endDate }
    );
  },
};
