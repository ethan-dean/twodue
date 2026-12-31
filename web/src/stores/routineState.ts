import type {
  Keyed,
  PendingRoutinePrompt,
  Routine,
  RoutineAnalytics,
  RoutineCompletion,
  RoutineDetail,
  RoutineStep,
} from '../types';
import { byNamePure, numberedPure, sortedPure } from '../utils/ordering';
import type { Next } from './ledger';

export type StepAction = 'complete' | 'skip';
export type Step = RoutineStep & Keyed;
export type Detail = Omit<RoutineDetail, 'steps'> & { steps: Step[] };

export interface Routines {
  routines: Routine[];
  prompts: PendingRoutinePrompt[];
  details: ReadonlyMap<number, Detail>;
  executions: ReadonlyMap<number, RoutineCompletion | null>;
  analytics: ReadonlyMap<number, RoutineAnalytics>;
}

export const emptyPure = (): Routines => ({
  routines: [],
  prompts: [],
  details: new Map(),
  executions: new Map(),
  analytics: new Map(),
});

export const stepKeyPure = (step: RoutineStep): string => `step-${step.id}`;

export const detailChangedPure = (state: Routines, id: number, change: Next<Detail>): Routines => {
  const detail = state.details.get(id);
  return detail ? { ...state, details: new Map(state.details).set(id, change(detail)) } : state;
};

export const stepsChangedPure = (state: Routines, id: number, change: Next<Step[]>): Routines =>
  detailChangedPure(state, id, detail => ({ ...detail, steps: change(detail.steps) }));

export const stepChangedPure = (
  state: Routines,
  id: number,
  key: string,
  change: Partial<Step>
): Routines =>
  stepsChangedPure(state, id, steps =>
    steps.map(step => (step.key === key ? { ...step, ...change } : step))
  );

export const countChangedPure = (state: Routines, id: number, difference: number): Routines => ({
  ...state,
  routines: state.routines.map(routine =>
    routine.id === id ? { ...routine, stepCount: routine.stepCount + difference } : routine
  ),
});

export const stepAddedPure = (state: Routines, id: number, added: Step): Routines =>
  countChangedPure(
    stepsChangedPure(state, id, steps => numberedPure([...steps, added])),
    id,
    1
  );

export const routineAddedPure = (state: Routines, added: Routine): Routines => ({
  ...state,
  routines: byNamePure([...state.routines, added], routine => routine.name),
});

export const routineRenamedPure = (state: Routines, id: number, name: string): Routines => {
  const routines = state.routines.map(entry => (entry.id === id ? { ...entry, name } : entry));
  return detailChangedPure(
    { ...state, routines: byNamePure(routines, routine => routine.name) },
    id,
    detail => ({ ...detail, name })
  );
};

const withoutPure = <T>(records: ReadonlyMap<number, T>, id: number): ReadonlyMap<number, T> =>
  new Map([...records].filter(([key]) => key !== id));

export const routineRemovedPure = (state: Routines, id: number): Routines => ({
  routines: state.routines.filter(routine => routine.id !== id),
  prompts: state.prompts.filter(prompt => prompt.routineId !== id),
  details: withoutPure(state.details, id),
  executions: withoutPure(state.executions, id),
  analytics: withoutPure(state.analytics, id),
});

export const routinesFetchedPure = (state: Routines, routines: Routine[]): Routines => {
  const isKnown = ([id]: [number, unknown]): boolean => routines.some(routine => routine.id === id);
  return {
    ...state,
    routines,
    details: new Map([...state.details].filter(isKnown)),
    executions: new Map([...state.executions].filter(isKnown)),
  };
};

export const promptRemovedPure = (state: Routines, id: number): Routines => ({
  ...state,
  prompts: state.prompts.filter(prompt => prompt.routineId !== id),
});

export const executionChangedPure = (
  state: Routines,
  id: number,
  execution: RoutineCompletion | null
): Routines => ({ ...state, executions: new Map(state.executions).set(id, execution) });

export const stepDonePure = (
  state: Routines,
  id: number,
  stepId: number,
  action: StepAction,
  completedAt: string
): Routines => {
  const execution = state.executions.get(id);
  if (!execution) return state;
  const status = action === 'complete' ? 'COMPLETED' : 'SKIPPED';
  const stepCompletions = execution.stepCompletions.map(step =>
    step.stepId === stepId ? { ...step, status, completedAt } : step
  ) as RoutineCompletion['stepCompletions'];
  return executionChangedPure(state, id, {
    ...execution,
    stepCompletions,
    completedSteps: stepCompletions.filter(step => step.status === 'COMPLETED').length,
    skippedSteps: stepCompletions.filter(step => step.status === 'SKIPPED').length,
  });
};

export const INDEX = 'routines';
export const PROMPTS = 'prompts';
const DETAIL = 'routine';
const EXECUTION = 'execution';

export const detailPartPure = (id: number): string => `${DETAIL} ${id}`;

export const executionPartPure = (id: number): string => `${EXECUTION} ${id}`;

export const partKindPure = (part: string): { kind: string; id: number } => {
  const [kind, id] = part.split(' ');
  return { kind, id: Number(id) };
};

export const partsPure = ({ prompts, details, executions }: Routines): string[] => [
  INDEX,
  ...(prompts.length > 0 ? [PROMPTS] : []),
  ...[...details.keys()].map(detailPartPure),
  ...[...executions.keys()].map(executionPartPure),
];

const detailContentPure = (detail: Detail | undefined): unknown =>
  detail && [
    detail.name,
    sortedPure(detail.steps).map(({ id, text, notes }) => [id, text, notes]),
    detail.schedules.map(({ dayOfWeek, promptTime }) => [dayOfWeek, promptTime]),
  ];

const statusesPure = (execution: RoutineCompletion, others: RoutineCompletion): unknown => {
  const ids = others.stepCompletions.map(step => step.stepId);
  return execution.stepCompletions
    .filter(step => ids.includes(step.stepId))
    .sort((first, second) => first.stepId - second.stepId)
    .map(({ stepId, status }) => [stepId, status]);
};

const isSameExecutionPure = (
  before: RoutineCompletion | null,
  after: RoutineCompletion | null
): boolean => {
  if (!before || !after) return before === after;
  const isSameRun = before.id === after.id;
  const [first, second] = [statusesPure(before, after), statusesPure(after, before)];
  return isSameRun && JSON.stringify(first) === JSON.stringify(second);
};

export const isSamePartPure = (before: Routines, after: Routines, part: string): boolean => {
  const { kind, id } = partKindPure(part);
  if (kind === PROMPTS) return true;
  if (kind === EXECUTION) {
    return isSameExecutionPure(before.executions.get(id) ?? null, after.executions.get(id) ?? null);
  }
  const contentPure = (state: Routines): unknown =>
    kind === DETAIL
      ? detailContentPure(state.details.get(id))
      : state.routines.map(routine => [routine.id, routine.name, routine.stepCount]);
  return JSON.stringify(contentPure(before)) === JSON.stringify(contentPure(after));
};

export const promptsReadPure = (state: Routines, prompts: PendingRoutinePrompt[]): Routines => ({
  ...state,
  prompts: prompts.filter(({ routineId }) =>
    state.prompts.some(prompt => prompt.routineId === routineId)
  ),
});
