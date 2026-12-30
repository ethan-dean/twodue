export interface User {
  id: number;
  email: string;
  timezone: string;
  accentColor?: string | null;
  createdAt?: string;
  updatedAt?: string;
}

export interface AuthResponse {
  token: string;
  user: User;
}

export interface RegistrationResponse {
  message: string;
  email: string;
}

export const RecurrenceType = {
  DAILY: 'DAILY',
  WEEKLY: 'WEEKLY',
  BIWEEKLY: 'BIWEEKLY',
  MONTHLY: 'MONTHLY',
  YEARLY: 'YEARLY',
} as const;

export type RecurrenceType = (typeof RecurrenceType)[keyof typeof RecurrenceType];

export interface Todo {
  id: number | null;
  text: string;
  assignedDate: string;
  instanceDate: string;
  position: number;
  recurringTodoId: number | null;
  isCompleted: boolean;
  completedAt: string | null;
  isRolledOver: boolean;
  isVirtual: boolean;
}

export interface RecurringTodo {
  id: number;
  text: string;
  recurrenceType: RecurrenceType;
  startDate: string;
  endDate: string | null;
}

export const EventType = {
  TODOS_CHANGED: 'TODOS_CHANGED',
  RECURRING_CHANGED: 'RECURRING_CHANGED',
  LATER_LIST_CHANGED: 'LATER_LIST_CHANGED',
  ROUTINE_CHANGED: 'ROUTINE_CHANGED',
} as const;

export type EventType = (typeof EventType)[keyof typeof EventType];

export interface EventMessage {
  type: EventType;
  data: {
    date?: string | null;
    listId?: number | null;
    routineId?: number | null;
    action?: string;
  };
  timestamp: string;
}

export interface LaterList {
  id: number;
  listName: string;
}

export interface LaterListTodo {
  id: number;
  text: string;
  isCompleted: boolean;
  completedAt: string | null;
  position: number;
}

export interface Routine {
  id: number;
  name: string;
  stepCount: number;
}

export interface RoutineStep {
  id: number;
  text: string;
  notes: string | null;
  position: number;
}

export interface RoutineSchedule {
  id: number;
  dayOfWeek: number;
  promptTime: string | null;
}

export interface RoutineDetail {
  id: number;
  name: string;
  steps: RoutineStep[];
  schedules: RoutineSchedule[];
}

export interface RoutineStepCompletion {
  id: number;
  stepId: number;
  stepText: string;
  stepNotes: string | null;
  stepPosition: number;
  status: 'PENDING' | 'COMPLETED' | 'SKIPPED';
  completedAt: string | null;
}

export interface RoutineCompletion {
  id: number;
  routineId: number;
  routineName: string;
  date: string;
  startedAt: string;
  completedAt: string | null;
  status: 'IN_PROGRESS' | 'COMPLETED' | 'ABANDONED';
  stepCompletions: RoutineStepCompletion[];
  totalSteps: number;
  completedSteps: number;
  skippedSteps: number;
}

export interface RoutineStepAnalytics {
  stepId: number;
  stepText: string;
  completedCount: number;
  skippedCount: number;
  completionRate: number;
}

export interface RoutineAnalytics {
  routineId: number;
  routineName: string;
  calendarData: Record<string, string>;
  currentStreak: number;
  longestStreak: number;
  completionRate: number;
  totalCompletions: number;
  totalAbandoned: number;
  stepAnalytics: RoutineStepAnalytics[];
}

export interface RoutineHistory {
  id: number;
  date: string;
  startedAt: string;
  completedAt: string | null;
  status: 'IN_PROGRESS' | 'COMPLETED' | 'ABANDONED';
  totalSteps: number;
  completedSteps: number;
  skippedSteps: number;
}

export interface PendingRoutinePrompt {
  routineId: number;
  routineName: string;
  stepCount: number;
  scheduledTime: string | null;
}

export interface ScheduleEntry {
  dayOfWeek: number;
  promptTime: string | null;
}

export type ViewMode = 1 | 3 | 5 | 7;

export type ImportFormat = 'TEUXDEUX' | 'TODUE';

export interface ImportStats {
  todosImported: number;
  recurringTodosImported: number;
  laterListsImported: number;
  laterListTodosImported: number;
  routinesImported: number;
  routineStepsImported: number;
  skipRecurringImported: number;
  warnings: string[];
}

export interface ImportResponse {
  success: boolean;
  message: string;
  stats: ImportStats | null;
}

export interface ExportTodo {
  id: number;
  text: string;
  assignedDate: string;
  instanceDate: string;
  position: number;
  recurringTodoRef: number | null;
  isCompleted: boolean;
  completedAt: string | null;
  isRolledOver: boolean;
}

export interface ExportRecurringTodo {
  id: number;
  exportRef: number;
  text: string;
  recurrenceType: string;
  startDate: string;
  endDate: string | null;
}

export interface ExportSkipRecurring {
  recurringTodoRef: number;
  skipDate: string;
}

export interface ExportLaterListTodo {
  id: number;
  text: string;
  isCompleted: boolean;
  completedAt: string | null;
  position: number;
}

export interface ExportLaterList {
  id: number;
  listName: string;
  todos: ExportLaterListTodo[];
}

export interface ExportRoutineStep {
  id: number;
  text: string;
  notes: string | null;
  position: number;
}

export interface ExportRoutineSchedule {
  dayOfWeek: number;
  promptTime: string | null;
}

export interface ExportRoutine {
  id: number;
  name: string;
  steps: ExportRoutineStep[];
  schedules: ExportRoutineSchedule[];
}

export interface TodueExport {
  version: string;
  exportedAt: string;
  userTimezone: string;
  todos: ExportTodo[];
  recurringTodos: ExportRecurringTodo[];
  skipRecurring: ExportSkipRecurring[];
  laterLists: ExportLaterList[];
  routines: ExportRoutine[];
}
