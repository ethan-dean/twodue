import { request } from './api';
import type {
  Versioned,
  Routine,
  RoutineDetail,
  RoutineStep,
  RoutineSchedule,
  RoutineCompletion,
  RoutineStepCompletion,
  RoutineAnalytics,
  PendingRoutinePrompt,
  ScheduleEntry,
} from '../types';

export const routineApi = {
  getAllRoutines(): Promise<Versioned<Routine[]>> {
    return request('routines');
  },

  getRoutineDetail(id: number): Promise<Versioned<RoutineDetail>> {
    return request('routine', { id });
  },

  createRoutine(version: number, name: string): Promise<Routine> {
    return request('createRoutine', { version, name });
  },

  updateRoutineName(version: number, id: number, name: string): Promise<Routine> {
    return request('updateRoutineName', { version, id, name });
  },

  deleteRoutine(version: number, id: number): Promise<{ message: string }> {
    return request('deleteRoutine', { version, id });
  },

  createStep(
    version: number,
    routineId: number,
    text: string,
    notes?: string
  ): Promise<RoutineStep> {
    return request('createRoutineStep', { version, routineId, text, notes });
  },

  updateStepText(
    version: number,
    routineId: number,
    stepId: number,
    text: string
  ): Promise<RoutineStep> {
    return request('updateRoutineStepText', { version, routineId, stepId, text });
  },

  updateStepNotes(
    version: number,
    routineId: number,
    stepId: number,
    notes: string | null
  ): Promise<RoutineStep> {
    return request('updateRoutineStepNotes', { version, routineId, stepId, notes });
  },

  updateStepPosition(
    version: number,
    routineId: number,
    stepId: number,
    position: number
  ): Promise<RoutineStep> {
    return request('updateRoutineStepPosition', { version, routineId, stepId, position });
  },

  deleteStep(version: number, routineId: number, stepId: number): Promise<{ message: string }> {
    return request('deleteRoutineStep', { version, routineId, stepId });
  },

  setSchedules(
    version: number,
    routineId: number,
    schedules: ScheduleEntry[]
  ): Promise<RoutineSchedule[]> {
    return request('setRoutineSchedules', { version, routineId, schedules });
  },

  getPendingPrompts(): Promise<Versioned<PendingRoutinePrompt[]>> {
    return request('pendingRoutinePrompts');
  },

  dismissPrompt(version: number, routineId: number): Promise<{ message: string }> {
    return request('dismissRoutinePrompt', { version, routineId });
  },

  quickCompleteRoutine(
    version: number,
    routineId: number,
    completedStepIds?: number[]
  ): Promise<RoutineCompletion> {
    return request('quickCompleteRoutine', { version, routineId, completedStepIds });
  },

  startRoutine(version: number, routineId: number): Promise<RoutineCompletion> {
    return request('startRoutine', { version, routineId });
  },

  getActiveExecution(routineId: number): Promise<Versioned<RoutineCompletion | null>> {
    return request('activeRoutineExecution', { routineId });
  },

  completeStep(
    version: number,
    completionId: number,
    stepId: number,
    action: 'complete' | 'skip'
  ): Promise<RoutineStepCompletion> {
    return request('completeRoutineStep', { version, completionId, stepId, action });
  },

  finishExecution(version: number, completionId: number): Promise<RoutineCompletion> {
    return request('finishRoutineExecution', { version, completionId });
  },

  abandonExecution(version: number, completionId: number): Promise<RoutineCompletion> {
    return request('abandonRoutineExecution', { version, completionId });
  },

  getAnalytics(
    routineId: number,
    startDate: string,
    endDate: string
  ): Promise<Versioned<RoutineAnalytics>> {
    return request('routineAnalytics', { routineId, startDate, endDate });
  },
};
