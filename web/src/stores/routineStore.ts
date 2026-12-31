import { State } from '../core/state';
import { eventService } from '../services/eventService';
import { routineApi } from '../services/routineApi';
import {
  EventType,
  type EventMessage,
  type Routine,
  type RoutineCompletion,
  type PendingRoutinePrompt,
  type ScheduleEntry,
} from '../types';
import type { Day } from '../utils/days';
import { removedPure, reorderedPure } from '../utils/ordering';
import { Keys } from './keys';
import type { Next, Reading } from './ledger';
import {
  countChangedPure,
  detailChangedPure,
  detailPartPure,
  emptyPure,
  executionChangedPure,
  executionPartPure,
  INDEX,
  isSamePartPure,
  partKindPure,
  partsPure,
  promptRemovedPure,
  PROMPTS,
  promptsReadPure,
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
import { readingPure, Store } from './store';

const same: Next<Routines> = state => state;

const routinePartsPure = (id: number): string[] => [
  INDEX,
  detailPartPure(id),
  executionPartPure(id),
];

class RoutineStore extends Store<Routines> {
  readonly arePromptsOpen = new State(false);
  private readonly keys = new Keys();
  private readonly preparing = new Set<number>();
  private readonly savedIds = new Map<string, number>();

  constructor() {
    super(emptyPure, { partsPure, isSamePure: isSamePartPure });
  }

  start(): void {
    void this.load(() => this.read(this.routinesReading()));
    void this.read(
      this.promptsReading((state, prompts) => {
        this.arePromptsOpen.write(prompts.length > 0);
        return { ...state, prompts };
      })
    );
  }

  listen(): void {
    eventService.subscribe([EventType.ROUTINE_CHANGED], message => this.receive(message));
    eventService.onResume(() => this.ledger.readAgain());
  }

  override clear(): void {
    super.clear();
    this.keys.clear();
    this.savedIds.clear();
    this.preparing.clear();
    this.arePromptsOpen.write(false);
  }

  state(): Routines {
    return this.shown.read();
  }

  loadDetail(id: number): void {
    void this.load(() => this.read(this.detailReading(id)));
  }

  async prepare(id: number): Promise<void> {
    if (this.preparing.has(id) || this.state().details.has(id)) return;
    this.preparing.add(id);
    await this.preload(this.detailReading(id));
    this.preparing.delete(id);
  }

  loadExecution(id: number): Promise<void> {
    return this.read(this.executionReading(id));
  }

  loadAnalytics(id: number, first: Day, last: Day): void {
    const reading = readingPure(
      `analytics ${id}`,
      [],
      () => routineApi.getAnalytics(id, first, last),
      (state: Routines, analytics) => ({
        ...state,
        analytics: new Map(state.analytics).set(id, analytics),
      })
    );
    void this.read(reading);
  }

  async create(name: string): Promise<Routine> {
    let created: Routine | null = null;
    await this.request({
      parts: [INDEX],
      apply: same,
      send: async (_, version) => {
        const routine = await routineApi.createRoutine(version, name);
        created = routine;
        return state => routineAddedPure(state, routine);
      },
    });
    return created!;
  }

  rename(id: number, name: string): void {
    this.edit(
      [...routinePartsPure(id), PROMPTS],
      state => routineRenamedPure(state, id, name),
      version => routineApi.updateRoutineName(version, id, name)
    );
  }

  delete(id: number): void {
    this.edit(
      [INDEX],
      state => routineRemovedPure(state, id),
      version => routineApi.deleteRoutine(version, id)
    );
  }

  setSchedules(id: number, entries: ScheduleEntry[]): void {
    const planned = entries.map((entry, index) => ({ ...entry, id: -1 - index }));
    this.change({
      parts: [detailPartPure(id)],
      apply: state => detailChangedPure(state, id, detail => ({ ...detail, schedules: planned })),
      send: async (_, version) => {
        const schedules = await routineApi.setSchedules(version, id, entries);
        return state => detailChangedPure(state, id, detail => ({ ...detail, schedules }));
      },
    });
  }

  createStep(id: number, text: string): Promise<void> {
    const { key, number } = this.keys.next();
    const added = { id: -number, key, text, notes: null, position: 0 };
    return this.request({
      parts: routinePartsPure(id),
      apply: state => stepAddedPure(state, id, added),
      send: async (_, version) => {
        const step = await routineApi.createStep(version, id, text);
        this.keys.link(stepKeyPure(step), key);
        this.savedIds.set(key, step.id);
        return state => stepChangedPure(state, id, key, { id: step.id });
      },
    });
  }

  updateStepText(id: number, step: Step, text: string): void {
    this.editStep(
      id,
      step,
      state => stepChangedPure(state, id, step.key, { text }),
      (stepId, version) => routineApi.updateStepText(version, id, stepId, text)
    );
  }

  updateStepNotes(id: number, step: Step, notes: string | null): void {
    this.editStep(
      id,
      step,
      state => stepChangedPure(state, id, step.key, { notes }),
      (stepId, version) => routineApi.updateStepNotes(version, id, stepId, notes)
    );
  }

  updateStepPosition(id: number, step: Step, index: number): void {
    const isMoved = (entry: Step): boolean => entry.key === step.key;
    this.editStep(
      id,
      step,
      state => stepsChangedPure(state, id, steps => reorderedPure(steps, isMoved, index)),
      (stepId, version) => routineApi.updateStepPosition(version, id, stepId, index)
    );
  }

  deleteStep(id: number, step: Step): void {
    const isRemoved = (entry: Step): boolean => entry.key === step.key;
    this.editStep(
      id,
      step,
      state =>
        countChangedPure(
          stepsChangedPure(state, id, steps => removedPure(steps, isRemoved)),
          id,
          -1
        ),
      (stepId, version) => routineApi.deleteStep(version, id, stepId)
    );
  }

  dismissPrompt(id: number): void {
    this.edit(
      [PROMPTS],
      state => promptRemovedPure(state, id),
      version => routineApi.dismissPrompt(version, id)
    );
  }

  quickComplete(id: number, completedStepIds?: number[]): void {
    this.edit(
      [PROMPTS, executionPartPure(id)],
      state => executionChangedPure(promptRemovedPure(state, id), id, null),
      version => routineApi.quickCompleteRoutine(version, id, completedStepIds)
    );
  }

  async startExecution(id: number): Promise<void> {
    await this.request({
      parts: [PROMPTS, executionPartPure(id)],
      apply: same,
      send: async (_, version) => {
        const execution = await routineApi.startRoutine(version, id);
        return state => executionChangedPure(promptRemovedPure(state, id), id, execution);
      },
    });
  }

  completeStep(execution: RoutineCompletion, stepId: number, action: StepAction): void {
    const completedAt = new Date().toISOString();
    this.edit(
      [executionPartPure(execution.routineId)],
      state => stepDonePure(state, execution.routineId, stepId, action, completedAt),
      version => routineApi.completeStep(version, execution.id, stepId, action)
    );
  }

  finishExecution({ id, routineId }: RoutineCompletion): void {
    this.edit(
      [executionPartPure(routineId)],
      state => executionChangedPure(state, routineId, null),
      version => routineApi.finishExecution(version, id)
    );
  }

  abandonExecution({ id, routineId }: RoutineCompletion): void {
    this.edit(
      [executionPartPure(routineId)],
      state => executionChangedPure(state, routineId, null),
      version => routineApi.abandonExecution(version, id)
    );
  }

  protected base(): string[] {
    return [INDEX];
  }

  protected readings(parts: string[]): Reading<Routines>[] {
    if (parts.includes(INDEX)) return [this.routinesReading()];
    return parts.map(part => {
      const { kind, id } = partKindPure(part);
      if (kind === PROMPTS) return this.promptsReading(promptsReadPure);
      return part === detailPartPure(id) ? this.detailReading(id) : this.executionReading(id);
    });
  }

  private edit(
    parts: string[],
    apply: Next<Routines>,
    request: (version: number) => Promise<unknown>
  ): void {
    this.change({ parts, apply, send: (_, version) => request(version).then(() => same) });
  }

  private editStep(
    id: number,
    step: Step,
    apply: Next<Routines>,
    request: (stepId: number, version: number) => Promise<unknown>
  ): void {
    this.change({
      parts: routinePartsPure(id),
      apply,
      send: (_, version) => {
        const stepId = this.savedIds.get(step.key) ?? step.id;
        return stepId > 0 ? request(stepId, version).then(() => same) : null;
      },
    });
  }

  private routinesReading(): Reading<Routines> {
    return readingPure(INDEX, [INDEX], routineApi.getAllRoutines, routinesFetchedPure);
  }

  private promptsReading(
    apply: (state: Routines, prompts: PendingRoutinePrompt[]) => Routines
  ): Reading<Routines> {
    return readingPure(PROMPTS, [PROMPTS], routineApi.getPendingPrompts, apply);
  }

  private executionReading(id: number): Reading<Routines> {
    const part = executionPartPure(id);
    return readingPure(
      part,
      [part],
      () => routineApi.getActiveExecution(id),
      (state, execution) => executionChangedPure(state, id, execution)
    );
  }

  private detailReading(id: number): Reading<Routines> {
    const part = detailPartPure(id);
    return readingPure(
      part,
      [part],
      () => routineApi.getRoutineDetail(id),
      (state, { steps, ...detail }) => ({
        ...state,
        details: new Map(state.details).set(id, {
          ...detail,
          steps: this.keys.keyed(steps, stepKeyPure),
        }),
      })
    );
  }

  private receive({ version, data: { routineId, action } }: EventMessage): void {
    const isRoutineEdit = Boolean(action?.startsWith('ROUTINE_'));
    const isNamed = (part: string): boolean => {
      const { kind, id } = partKindPure(part);
      if (kind === INDEX) return isRoutineEdit;
      if (kind === PROMPTS) return true;
      if (id !== routineId) return false;
      return isRoutineEdit || part === executionPartPure(id);
    };
    this.ledger.hear({ version, isNamed });
    const isRun = !isRoutineEdit && action !== 'PROMPT_DISMISSED';
    if (isRun && routineId && !this.state().executions.has(routineId)) {
      this.ledger.want(executionPartPure(routineId));
    }
  }
}

export const routineStore = new RoutineStore();
