import { routineApi } from '../services/routineApi';
import type { Routine, RoutineDetail, RoutineStep, ScheduleEntry } from '../types';
import { numberedPure, removedPure, reorderedPure } from '../utils/ordering';
import type { RoutineData } from './useRoutineData';

const byNamePure = (routines: Routine[]): Routine[] =>
  [...routines].sort((first, second) => first.name.localeCompare(second.name));

export const useRoutineChanges = ({
  mutate,
  readRoutines,
  readDetail,
  setRoutines,
  setDetails,
}: RoutineData) => {
  const changeDetail = (id: number, change: (detail: RoutineDetail) => RoutineDetail): void =>
    setDetails(details => {
      const detail = details.get(id);
      return detail ? new Map(details).set(id, change(detail)) : details;
    });

  const restore = async (id: number): Promise<void> => {
    await Promise.all([readRoutines(), readDetail(id)]);
  };

  return {
    createRoutine: async (name: string): Promise<Routine> => {
      let created: Routine | undefined;
      await mutate(async () => {
        const routine = await routineApi.createRoutine(name);
        setRoutines(routines => byNamePure([...routines, routine]));
        created = routine;
      }, readRoutines);
      return created!;
    },

    updateRoutineName: (id: number, name: string): Promise<void> =>
      mutate(
        async () => {
          setRoutines(routines =>
            byNamePure(routines.map(entry => (entry.id === id ? { ...entry, name } : entry)))
          );
          changeDetail(id, detail => ({ ...detail, name }));
          await routineApi.updateRoutineName(id, name);
        },
        () => restore(id)
      ),

    deleteRoutine: (id: number): Promise<void> =>
      mutate(async () => {
        setRoutines(routines => routines.filter(routine => routine.id !== id));
        await routineApi.deleteRoutine(id);
      }, readRoutines),

    setSchedules: (id: number, entries: ScheduleEntry[]): Promise<void> =>
      mutate(async () => {
        const schedules = await routineApi.setSchedules(id, entries);
        changeDetail(id, detail => ({ ...detail, schedules }));
      }),
  };
};

export const useStepChanges = ({ mutate, readDetail, setRoutines, setDetails }: RoutineData) => {
  const changeSteps = (id: number, change: (steps: RoutineStep[]) => RoutineStep[]): void =>
    setDetails(details => {
      const detail = details.get(id);
      if (!detail) return details;
      return new Map(details).set(id, { ...detail, steps: change(detail.steps) });
    });

  const changeCount = (id: number, difference: number): void =>
    setRoutines(routines =>
      routines.map(routine =>
        routine.id === id ? { ...routine, stepCount: routine.stepCount + difference } : routine
      )
    );

  const changeStep = (id: number, stepId: number, change: Partial<RoutineStep>): void =>
    changeSteps(id, steps =>
      steps.map(step => (step.id === stepId ? { ...step, ...change } : step))
    );

  const mutateSteps = (id: number, action: () => Promise<void>): Promise<void> =>
    mutate(action, () => readDetail(id));

  return {
    createStep: (id: number, text: string): Promise<void> =>
      mutateSteps(id, async () => {
        const created = await routineApi.createStep(id, text);
        changeSteps(id, steps => numberedPure([...steps, created]));
        changeCount(id, 1);
      }),

    updateStepText: (id: number, stepId: number, text: string): Promise<void> =>
      mutateSteps(id, async () => {
        changeStep(id, stepId, { text });
        await routineApi.updateStepText(id, stepId, text);
      }),

    updateStepNotes: (id: number, stepId: number, notes: string | null): Promise<void> =>
      mutateSteps(id, async () => {
        changeStep(id, stepId, { notes });
        await routineApi.updateStepNotes(id, stepId, notes);
      }),

    updateStepPosition: (id: number, stepId: number, index: number): Promise<void> =>
      mutateSteps(id, async () => {
        changeSteps(id, steps => reorderedPure(steps, step => step.id === stepId, index));
        await routineApi.updateStepPosition(id, stepId, index);
      }),

    deleteStep: (id: number, stepId: number): Promise<void> =>
      mutateSteps(id, async () => {
        changeSteps(id, steps => removedPure(steps, step => step.id === stepId));
        changeCount(id, -1);
        await routineApi.deleteStep(id, stepId);
      }),
  };
};
