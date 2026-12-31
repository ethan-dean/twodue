import { State } from '../core/state';
import { eventService } from '../services/eventService';
import { routineApi } from '../services/routineApi';
import {
  EventType,
  type EventMessage,
  type Routine,
  type RoutineCompletion,
  type RoutineDetail,
  type ScheduleEntry,
} from '../types';
import type { Day } from '../utils/days';
import { removedPure, reorderedPure } from '../utils/ordering';
import { Keys } from './keys';
import type { Next } from './ledger';
import {
  countChangedPure,
  detailChangedPure,
  emptyPure,
  executionChangedPure,
  promptRemovedPure,
  routineAddedPure,
  routineRemovedPure,
  routineRenamedPure,
  routinesFetchedPure,
  stepAddedPure,
  stepChangedPure,
  stepDonePure,
  stepKeyPure,
  stepsChangedPure,
  type Routines,
  type Step,
  type StepAction,
} from './routineState';
import { Store } from './store';

const same: Next<Routines> = state => state;

class RoutineStore extends Store<Routines> {
  readonly arePromptsOpen = new State(false);
  private readonly keys = new Keys();
  private readonly preparing = new Set<number>();
  private readonly savedIds = new Map<string, number>();

  constructor() {
    super(emptyPure);
  }

  start(): void {
    void this.load(() => this.readRoutines());
    void this.readPrompts();
  }

  listen(): void {
    eventService.subscribe([EventType.ROUTINE_CHANGED], message => this.receive(message));
    eventService.onResume(() => void this.readAll());
  }

  override clear(): void {
    super.clear();
    this.keys.clear();
    this.savedIds.clear();
    this.preparing.clear();
    this.arePromptsOpen.write(false);
  }

  state(): Routines {
    return this.ledger.shown.read();
  }

  loadDetail(id: number): void {
    void this.load(() => this.readDetail(id));
  }

  async prepare(id: number): Promise<void> {
    if (this.preparing.has(id) || this.state().details.has(id)) return;
    this.preparing.add(id);
    const { fetch, apply } = this.detailReading(id);
    await this.preload({
      key: `prepare ${id}`,
      fetch,
      apply: (state: Routines, detail: RoutineDetail) =>
        state.details.has(id) ? state : apply(state, detail),
    });
    this.preparing.delete(id);
  }

  loadExecution(id: number): Promise<void> {
    return this.read({
      key: `execution ${id}`,
      fetch: () => routineApi.getActiveExecution(id),
      apply: (state, execution: RoutineCompletion | null) =>
        executionChangedPure(state, id, execution),
    });
  }

  loadAnalytics(id: number, first: Day, last: Day): void {
    void this.read({
      key: `analytics ${id}`,
      fetch: () => routineApi.getAnalytics(id, first, last),
      apply: (state, analytics) => ({
        ...state,
        analytics: new Map(state.analytics).set(id, analytics),
      }),
    });
  }

  async create(name: string): Promise<Routine> {
    let created: Routine | null = null;
    await this.request({
      apply: same,
      send: async () => {
        const routine = await routineApi.createRoutine(name);
        created = routine;
        return state => routineAddedPure(state, routine);
      },
    });
    return created!;
  }

  rename(id: number, name: string): void {
    this.edit(
      state => routineRenamedPure(state, id, name),
      () => routineApi.updateRoutineName(id, name)
    );
  }

  delete(id: number): void {
    this.edit(
      state => routineRemovedPure(state, id),
      () => routineApi.deleteRoutine(id)
    );
  }

  setSchedules(id: number, entries: ScheduleEntry[]): void {
    const planned = entries.map((entry, index) => ({ ...entry, id: -1 - index }));
    this.change({
      apply: state => detailChangedPure(state, id, detail => ({ ...detail, schedules: planned })),
      send: async () => {
        const schedules = await routineApi.setSchedules(id, entries);
        return state => detailChangedPure(state, id, detail => ({ ...detail, schedules }));
      },
    });
  }

  createStep(id: number, text: string): Promise<void> {
    const { key, number } = this.keys.next();
    const added = { id: -number, key, text, notes: null, position: 0 };
    return this.request({
      apply: state => stepAddedPure(state, id, added),
      send: async () => {
        const step = await routineApi.createStep(id, text);
        this.keys.link(stepKeyPure(step), key);
        this.savedIds.set(key, step.id);
        return state => stepChangedPure(state, id, key, { id: step.id });
      },
    });
  }

  updateStepText(id: number, step: Step, text: string): void {
    this.editStep(
      step,
      state => stepChangedPure(state, id, step.key, { text }),
      stepId => routineApi.updateStepText(id, stepId, text)
    );
  }

  updateStepNotes(id: number, step: Step, notes: string | null): void {
    this.editStep(
      step,
      state => stepChangedPure(state, id, step.key, { notes }),
      stepId => routineApi.updateStepNotes(id, stepId, notes)
    );
  }

  updateStepPosition(id: number, step: Step, index: number): void {
    const isMoved = (entry: Step): boolean => entry.key === step.key;
    this.editStep(
      step,
      state => stepsChangedPure(state, id, steps => reorderedPure(steps, isMoved, index)),
      stepId => routineApi.updateStepPosition(id, stepId, index)
    );
  }

  deleteStep(id: number, step: Step): void {
    const isRemoved = (entry: Step): boolean => entry.key === step.key;
    this.editStep(
      step,
      state =>
        countChangedPure(
          stepsChangedPure(state, id, steps => removedPure(steps, isRemoved)),
          id,
          -1
        ),
      stepId => routineApi.deleteStep(id, stepId)
    );
  }

  dismissPrompt(id: number): void {
    this.edit(
      state => promptRemovedPure(state, id),
      () => routineApi.dismissPrompt(id)
    );
  }

  quickComplete(id: number, completedStepIds?: number[]): void {
    this.edit(
      state => executionChangedPure(promptRemovedPure(state, id), id, null),
      () => routineApi.quickCompleteRoutine(id, completedStepIds)
    );
  }

  async startExecution(id: number): Promise<void> {
    await this.request({
      apply: same,
      send: async () => {
        const execution = await routineApi.startRoutine(id);
        return state => executionChangedPure(promptRemovedPure(state, id), id, execution);
      },
    });
  }

  completeStep(execution: RoutineCompletion, stepId: number, action: StepAction): void {
    const completedAt = new Date().toISOString();
    this.edit(
      state => stepDonePure(state, execution.routineId, stepId, action, completedAt),
      () => routineApi.completeStep(execution.id, stepId, action)
    );
  }

  finishExecution({ id, routineId }: RoutineCompletion): void {
    this.edit(
      state => executionChangedPure(state, routineId, null),
      () => routineApi.finishExecution(id)
    );
  }

  abandonExecution({ id, routineId }: RoutineCompletion): void {
    this.edit(
      state => executionChangedPure(state, routineId, null),
      () => routineApi.abandonExecution(id)
    );
  }

  protected async readAll(): Promise<void> {
    await this.readRoutines();
    const { details, executions } = this.state();
    await Promise.all([
      ...[...details.keys()].map(id => this.readDetail(id)),
      ...[...executions.keys()].map(id => this.loadExecution(id)),
    ]);
  }

  private edit(apply: Next<Routines>, request: () => Promise<unknown>): void {
    this.change({ apply, send: () => request().then(() => same) });
  }

  private editStep(
    step: Step,
    apply: Next<Routines>,
    request: (id: number) => Promise<unknown>
  ): void {
    this.change({
      apply,
      send: () => {
        const id = this.savedIds.get(step.key) ?? step.id;
        return id > 0 ? request(id).then(() => same) : null;
      },
    });
  }

  private readRoutines(): Promise<void> {
    return this.read({
      key: 'routines',
      fetch: routineApi.getAllRoutines,
      apply: routinesFetchedPure,
    });
  }

  private readPrompts(): Promise<void> {
    return this.read({
      key: 'prompts',
      fetch: routineApi.getPendingPrompts,
      apply: (state, prompts) => {
        this.arePromptsOpen.write(prompts.length > 0);
        return { ...state, prompts };
      },
    });
  }

  private readDetail(id: number): Promise<void> {
    return this.read(this.detailReading(id));
  }

  private detailReading(id: number) {
    return {
      key: `detail ${id}`,
      fetch: () => routineApi.getRoutineDetail(id),
      apply: (state: Routines, { steps, ...detail }: RoutineDetail): Routines => ({
        ...state,
        details: new Map(state.details).set(id, {
          ...detail,
          steps: this.keys.keyed(steps, stepKeyPure),
        }),
      }),
    };
  }

  private receive({ data: { routineId, action } }: EventMessage): void {
    if (!action?.startsWith('ROUTINE_')) {
      if (routineId) void this.loadExecution(routineId);
      return;
    }
    void this.readRoutines();
    if (action === 'ROUTINE_UPDATED' && routineId && this.state().details.has(routineId)) {
      void this.readDetail(routineId);
    }
  }
}

export const routineStore = new RoutineStore();
