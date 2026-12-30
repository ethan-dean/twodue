import { request } from './api';
import type {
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
  getAllRoutines(): Promise<Routine[]> {
    return request('routines');
  },

  getRoutineDetail(id: number): Promise<RoutineDetail> {
    return request('routine', { id });
  },

  createRoutine(name: string): Promise<Routine> {
    return request('createRoutine', { name });
  },

  updateRoutineName(id: number, name: string): Promise<Routine> {
    return request('updateRoutineName', { id, name });
  },

  deleteRoutine(id: number): Promise<{ message: string }> {
    return request('deleteRoutine', {
      id,
    });
  },

  createStep(routineId: number, text: string, notes?: string): Promise<RoutineStep> {
    return request('createRoutineStep', { routineId, text, notes });
  },

  updateStepText(routineId: number, stepId: number, text: string): Promise<RoutineStep> {
    return request('updateRoutineStepText', { routineId, stepId, text });
  },

  updateStepNotes(routineId: number, stepId: number, notes: string | null): Promise<RoutineStep> {
    return request('updateRoutineStepNotes', { routineId, stepId, notes });
  },

  updateStepPosition(routineId: number, stepId: number, position: number): Promise<RoutineStep> {
    return request('updateRoutineStepPosition', { routineId, stepId, position });
  },

  deleteStep(routineId: number, stepId: number): Promise<{ message: string }> {
    return request('deleteRoutineStep', { routineId, stepId });
  },

  setSchedules(routineId: number, schedules: ScheduleEntry[]): Promise<RoutineSchedule[]> {
    return request('setRoutineSchedules', { routineId, schedules });
  },

  getPendingPrompts(): Promise<PendingRoutinePrompt[]> {
    return request('pendingRoutinePrompts');
  },

  dismissPrompt(routineId: number): Promise<{ message: string }> {
    return request('dismissRoutinePrompt', { routineId });
  },

  quickCompleteRoutine(routineId: number, completedStepIds?: number[]): Promise<RoutineCompletion> {
    return request('quickCompleteRoutine', { routineId, completedStepIds });
  },

  startRoutine(routineId: number): Promise<RoutineCompletion> {
    return request('startRoutine', { routineId });
  },

  getActiveExecution(routineId: number): Promise<RoutineCompletion | null> {
    return request('activeRoutineExecution', { routineId });
  },

  completeStep(
    completionId: number,
    stepId: number,
    action: 'complete' | 'skip'
  ): Promise<RoutineStepCompletion> {
    return request('completeRoutineStep', { completionId, stepId, action });
  },

  finishExecution(completionId: number): Promise<RoutineCompletion> {
    return request('finishRoutineExecution', { completionId });
  },

  abandonExecution(completionId: number): Promise<RoutineCompletion> {
    return request('abandonRoutineExecution', { completionId });
  },

  getAnalytics(routineId: number, startDate: string, endDate: string): Promise<RoutineAnalytics> {
    return request('routineAnalytics', { routineId, startDate, endDate });
  },
};
