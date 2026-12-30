import { routineApi } from '../services/routineApi';
import type { RoutineCompletion } from '../types';
import type { RoutineData } from './useRoutineData';

export type StepAction = 'complete' | 'skip';

const stepDonePure = (
  execution: RoutineCompletion,
  stepId: number,
  action: StepAction,
  completedAt: string
): RoutineCompletion => {
  const status = action === 'complete' ? 'COMPLETED' : 'SKIPPED';
  const stepCompletions = execution.stepCompletions.map(step =>
    step.stepId === stepId ? { ...step, status, completedAt } : step
  ) as RoutineCompletion['stepCompletions'];
  return {
    ...execution,
    stepCompletions,
    completedSteps: stepCompletions.filter(step => step.status === 'COMPLETED').length,
    skippedSteps: stepCompletions.filter(step => step.status === 'SKIPPED').length,
  };
};

export const useExecutionChanges = ({
  mutate,
  loadActiveExecution,
  setExecutions,
  setPendingPrompts,
}: RoutineData) => {
  const setExecution = (id: number, execution: RoutineCompletion | null): void =>
    setExecutions(executions => new Map(executions).set(id, execution));

  const removePrompt = (id: number): void =>
    setPendingPrompts(prompts => prompts.filter(prompt => prompt.routineId !== id));

  return {
    dismissPrompt: (id: number): Promise<void> =>
      mutate(async () => {
        await routineApi.dismissPrompt(id);
        removePrompt(id);
      }),

    quickCompleteRoutine: (id: number, completedStepIds?: number[]): Promise<void> =>
      mutate(async () => {
        await routineApi.quickCompleteRoutine(id, completedStepIds);
        removePrompt(id);
        setExecution(id, null);
      }),

    startRoutine: (id: number): Promise<void> =>
      mutate(async () => {
        setExecution(id, await routineApi.startRoutine(id));
        removePrompt(id);
      }),

    completeStep: (
      execution: RoutineCompletion,
      stepId: number,
      action: StepAction
    ): Promise<void> =>
      mutate(
        async () => {
          const completedAt = new Date().toISOString();
          setExecution(execution.routineId, stepDonePure(execution, stepId, action, completedAt));
          await routineApi.completeStep(execution.id, stepId, action);
        },
        () => loadActiveExecution(execution.routineId)
      ),

    finishExecution: (execution: RoutineCompletion): Promise<void> =>
      mutate(async () => {
        await routineApi.finishExecution(execution.id);
        setExecution(execution.routineId, null);
      }),

    abandonExecution: (execution: RoutineCompletion): Promise<void> =>
      mutate(async () => {
        await routineApi.abandonExecution(execution.id);
        setExecution(execution.routineId, null);
      }),
  };
};
