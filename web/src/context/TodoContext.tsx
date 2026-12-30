import React, {
  createContext,
  useContext,
  useState,
  useEffect,
  useCallback,
  useRef,
  type ReactNode,
} from 'react';
import type { Todo, EventMessage } from '../types';
import { EventType } from '../types';
import { todoApi } from '../services/todoApi';
import { eventService } from '../services/eventService';
import { handleApiError } from '../services/api';
import { useAuth } from './AuthContext';
import { formatDateForAPI, getCurrentDate, getDateRange } from '../utils/dateUtils';

type ViewMode = 1 | 3 | 5 | 7;

interface TodoContextType {
  todos: Map<string, Todo[]>;
  selectedDate: Date;
  viewMode: ViewMode;
  isLoading: boolean;
  error: string | null;
  todoInMoveMode: Todo | null;
  loadTodosForDate: (date: Date) => Promise<void>;
  loadTodosForDateRange: (startDate: Date, endDate: Date) => Promise<void>;
  createTodo: (text: string, date: Date) => Promise<void>;
  updateTodoText: (
    id: number,
    text: string,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    assignedDate: string
  ) => Promise<void>;
  updateTodoPosition: (
    id: number,
    position: number,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    assignedDate: string
  ) => Promise<void>;
  completeTodo: (
    id: number,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    assignedDate: string
  ) => Promise<void>;
  uncompleteTodo: (
    id: number,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    assignedDate: string
  ) => Promise<void>;
  deleteTodo: (
    id: number | null,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    deleteAllFuture?: boolean
  ) => Promise<void>;
  moveTodo: (todo: Todo, toDate: Date) => Promise<void>;
  setTodoInMoveMode: (todo: Todo | null) => void;
  setViewMode: (mode: ViewMode) => void;
  changeDate: (newDate: Date) => void;
  clearError: () => void;
}

const TodoContext = createContext<TodoContextType | undefined>(undefined);

interface TodoProviderProps {
  children: ReactNode;
}

export const TodoProvider: React.FC<TodoProviderProps> = ({ children }) => {
  const { isAuthenticated } = useAuth();
  const [todos, setTodos] = useState<Map<string, Todo[]>>(new Map());
  const [selectedDate, setSelectedDate] = useState<Date>(getCurrentDate());

  const [viewMode, setViewModeState] = useState<ViewMode>(() => {
    const savedMode = localStorage.getItem('todue_view_mode');
    if (savedMode) {
      const mode = parseInt(savedMode, 10);
      if ([1, 3, 5, 7].includes(mode)) return mode as ViewMode;
    }
    return window.innerWidth >= 768 ? 3 : 1;
  });

  const setViewMode = (mode: ViewMode) => {
    setViewModeState(mode);
    localStorage.setItem('todue_view_mode', mode.toString());
  };

  const [isLoading, setIsLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [todoInMoveMode, setTodoInMoveMode] = useState<Todo | null>(null);

  const selectedDateRef = useRef(selectedDate);
  const viewModeRef = useRef(viewMode);

  const pendingMutationCountRef = useRef<number>(0);

  const decrementPendingMutations = useCallback(() => {
    setTimeout(() => {
      pendingMutationCountRef.current--;
    }, 500);
  }, []);

  useEffect(() => {
    selectedDateRef.current = selectedDate;
  }, [selectedDate]);

  useEffect(() => {
    viewModeRef.current = viewMode;
  }, [viewMode]);

  const parseDateString = useCallback((dateStr: string): Date => {
    const [year, month, day] = dateStr.split('-').map(Number);
    return new Date(year, month - 1, day);
  }, []);

  const areTodosEqual = (todos1: Todo[], todos2: Todo[]): boolean => {
    if (todos1.length !== todos2.length) return false;

    const sorted1 = [...todos1].sort((a, b) => {
      const idA = a.id ?? a.instanceDate;
      const idB = b.id ?? b.instanceDate;
      return String(idA).localeCompare(String(idB));
    });

    const sorted2 = [...todos2].sort((a, b) => {
      const idA = a.id ?? a.instanceDate;
      const idB = b.id ?? b.instanceDate;
      return String(idA).localeCompare(String(idB));
    });

    return sorted1.every((todo1, index) => {
      const todo2 = sorted2[index];

      return (
        todo1.id === todo2.id &&
        todo1.text === todo2.text &&
        todo1.position === todo2.position &&
        todo1.isCompleted === todo2.isCompleted &&
        todo1.assignedDate === todo2.assignedDate &&
        todo1.instanceDate === todo2.instanceDate &&
        todo1.recurringTodoId === todo2.recurringTodoId &&
        todo1.isRolledOver === todo2.isRolledOver &&
        todo1.isVirtual === todo2.isVirtual
      );
    });
  };

  const loadTodosForDate = useCallback(
    async (date: Date, silent: boolean = false): Promise<void> => {
      if (!silent) {
        setIsLoading(true);
      }
      setError(null);
      try {
        const dateStr = formatDateForAPI(date);
        const fetchedTodos = await todoApi.getTodosForDate(dateStr);

        if (pendingMutationCountRef.current > 0) {
          return;
        }

        setTodos(prevTodos => {
          const currentTodos = prevTodos.get(dateStr);

          if (currentTodos && areTodosEqual(currentTodos, fetchedTodos)) {
            return prevTodos;
          }

          const newTodos = new Map(prevTodos);
          newTodos.set(dateStr, fetchedTodos);
          return newTodos;
        });
      } catch (err) {
        const errorMessage = handleApiError(err);
        setError(errorMessage);
        console.error('Failed to load todos:', err);
      } finally {
        if (!silent) {
          setIsLoading(false);
        }
      }
    },
    []
  );

  const loadTodosForDateRange = useCallback(
    async (startDate: Date, endDate: Date, silent: boolean = false): Promise<void> => {
      if (!silent) {
        setIsLoading(true);
      }
      setError(null);
      try {
        const startDateStr = formatDateForAPI(startDate);
        const endDateStr = formatDateForAPI(endDate);
        const fetchedTodos = await todoApi.getTodosForDateRange(startDateStr, endDateStr);

        if (pendingMutationCountRef.current > 0) {
          return;
        }

        const todosByDate = new Map<string, Todo[]>();
        fetchedTodos.forEach(todo => {
          const dateKey = todo.assignedDate;
          if (!todosByDate.has(dateKey)) {
            todosByDate.set(dateKey, []);
          }
          todosByDate.get(dateKey)!.push(todo);
        });

        setTodos(prevTodos => {
          const newTodos = new Map(prevTodos);
          let hasChanges = false;

          todosByDate.forEach((fetchedTodosForDate, dateKey) => {
            const currentTodosForDate = prevTodos.get(dateKey);

            if (!currentTodosForDate || !areTodosEqual(currentTodosForDate, fetchedTodosForDate)) {
              newTodos.set(dateKey, fetchedTodosForDate);
              hasChanges = true;
            }
          });

          return hasChanges ? newTodos : prevTodos;
        });
      } catch (err) {
        const errorMessage = handleApiError(err);
        setError(errorMessage);
        console.error('Failed to load todos:', err);
      } finally {
        if (!silent) {
          setIsLoading(false);
        }
      }
    },
    []
  );

  const loadTodosForCurrentView = useCallback(
    async (silent: boolean = false): Promise<void> => {
      if (viewMode === 1) {
        await loadTodosForDate(selectedDate, silent);
      } else {
        const dates = getDateRange(selectedDate, viewMode);
        await loadTodosForDateRange(dates[0], dates[dates.length - 1], silent);
      }
    },
    [viewMode, selectedDate, loadTodosForDate, loadTodosForDateRange]
  );

  const createTodo = async (text: string, date: Date): Promise<void> => {
    pendingMutationCountRef.current++;

    setError(null);
    try {
      const dateStr = formatDateForAPI(date);

      const newTodo = await todoApi.createTodo(text, dateStr);

      addTodoToState(newTodo);
    } catch (err) {
      const errorMessage = handleApiError(err);
      setError(errorMessage);
      throw new Error(errorMessage);
    } finally {
      decrementPendingMutations();
    }
  };

  const updateTodoText = async (
    id: number,
    text: string,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    assignedDate: string
  ): Promise<void> => {
    pendingMutationCountRef.current++;

    setTodos(prevTodos => {
      const newTodos = new Map(prevTodos);
      const dateList = newTodos.get(assignedDate) || [];

      const updatedList = dateList.map(t => {
        if (isVirtual && t.recurringTodoId === recurringTodoId && t.instanceDate === instanceDate) {
          return { ...t, text };
        }
        if (!isVirtual && t.id === id) {
          return { ...t, text };
        }
        return t;
      });

      newTodos.set(assignedDate, updatedList);
      return newTodos;
    });

    setError(null);
    try {
      let updatedTodo: Todo;
      if (isVirtual && recurringTodoId) {
        updatedTodo = await todoApi.updateVirtualTodoText(recurringTodoId, instanceDate, text);
      } else {
        updatedTodo = await todoApi.updateTodoText(id, text);
      }

      updateTodoInState(updatedTodo);
    } catch (err) {
      await loadTodosForDate(parseDateString(assignedDate), true);

      const errorMessage = handleApiError(err);
      setError(errorMessage);
      throw new Error(errorMessage);
    } finally {
      decrementPendingMutations();
    }
  };

  const updateTodoPosition = async (
    id: number,
    position: number,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    assignedDate: string
  ): Promise<void> => {
    pendingMutationCountRef.current++;

    setError(null);

    setTodos(prevTodos => {
      const newTodos = new Map(prevTodos);
      const dateList = newTodos.get(assignedDate) || [];

      const todoIndex = dateList.findIndex(t =>
        isVirtual
          ? t.isVirtual && t.recurringTodoId === recurringTodoId && t.instanceDate === instanceDate
          : t.id === id
      );

      if (todoIndex === -1) {
        return prevTodos;
      }

      const sortedList = [...dateList].sort((a, b) => a.position - b.position);

      const sortedIndex = sortedList.findIndex(t =>
        isVirtual
          ? t.isVirtual && t.recurringTodoId === recurringTodoId && t.instanceDate === instanceDate
          : t.id === id
      );

      if (sortedIndex === -1 || sortedIndex === position) {
        return prevTodos;
      }

      const [movedTodo] = sortedList.splice(sortedIndex, 1);
      sortedList.splice(position, 0, movedTodo);

      const reorderedList = sortedList.map((todo, index) => ({
        ...todo,
        position: index + 1,
      }));

      newTodos.set(assignedDate, reorderedList);
      return newTodos;
    });

    try {
      if (isVirtual && recurringTodoId) {
        await todoApi.updateVirtualTodoPosition(recurringTodoId, instanceDate, position);
      } else {
        await todoApi.updateTodoPosition(id, position);
      }
    } catch (err) {
      await loadTodosForDate(parseDateString(assignedDate), true);

      const errorMessage = handleApiError(err);
      setError(errorMessage);
      throw new Error(errorMessage);
    } finally {
      decrementPendingMutations();
    }
  };

  const completeTodo = async (
    id: number,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    assignedDate: string
  ): Promise<void> => {
    pendingMutationCountRef.current++;

    setError(null);

    setTodos(prevTodos => {
      const newTodos = new Map(prevTodos);
      const dateList = newTodos.get(assignedDate) || [];

      const sortedList = [...dateList].sort((a, b) => a.position - b.position);

      const oldIndex = sortedList.findIndex(t =>
        isVirtual
          ? t.isVirtual && t.recurringTodoId === recurringTodoId && t.instanceDate === instanceDate
          : t.id === id
      );

      if (oldIndex === -1) {
        return prevTodos;
      }

      let firstCompletedIndex = sortedList.length;
      for (let i = 0; i < sortedList.length; i++) {
        if (sortedList[i].isCompleted) {
          firstCompletedIndex = i;
          break;
        }
      }

      const movedTodo = sortedList.splice(oldIndex, 1)[0];
      movedTodo.isCompleted = true;
      movedTodo.completedAt = new Date().toISOString();

      const newIndex =
        firstCompletedIndex > oldIndex ? firstCompletedIndex - 1 : firstCompletedIndex;
      sortedList.splice(newIndex, 0, movedTodo);

      const startIdx = Math.min(oldIndex, newIndex);
      const endIdx = Math.max(oldIndex, newIndex);
      for (let i = startIdx; i <= endIdx; i++) {
        sortedList[i].position = i + 1;
      }

      newTodos.set(assignedDate, sortedList);
      return newTodos;
    });

    try {
      if (isVirtual && recurringTodoId) {
        await todoApi.completeVirtualTodo(recurringTodoId, instanceDate);
      } else {
        await todoApi.completeTodo(id);
      }
    } catch (err) {
      await loadTodosForDate(parseDateString(assignedDate), true);

      const errorMessage = handleApiError(err);
      setError(errorMessage);
      throw new Error(errorMessage);
    } finally {
      decrementPendingMutations();
    }
  };

  const uncompleteTodo = async (
    id: number,
    _isVirtual: boolean,
    _recurringTodoId: number | null,
    _instanceDate: string,
    assignedDate: string
  ): Promise<void> => {
    pendingMutationCountRef.current++;

    setError(null);

    setTodos(prevTodos => {
      const newTodos = new Map(prevTodos);
      const dateList = newTodos.get(assignedDate) || [];

      const sortedList = [...dateList].sort((a, b) => a.position - b.position);

      const oldIndex = sortedList.findIndex(t => t.id === id);

      if (oldIndex === -1) {
        return prevTodos;
      }

      let firstCompletedIndex = sortedList.length;
      for (let i = 0; i < sortedList.length; i++) {
        if (sortedList[i].isCompleted && sortedList[i].id !== id) {
          firstCompletedIndex = i;
          break;
        }
      }

      const movedTodo = sortedList.splice(oldIndex, 1)[0];
      movedTodo.isCompleted = false;
      movedTodo.completedAt = null;

      const newIndex =
        firstCompletedIndex > oldIndex ? firstCompletedIndex - 1 : firstCompletedIndex;
      sortedList.splice(newIndex, 0, movedTodo);

      const startIdx = Math.min(oldIndex, newIndex);
      const endIdx = Math.max(oldIndex, newIndex);
      for (let i = startIdx; i <= endIdx; i++) {
        sortedList[i].position = i + 1;
      }

      newTodos.set(assignedDate, sortedList);
      return newTodos;
    });

    try {
      await todoApi.uncompleteTodo(id);
    } catch (err) {
      await loadTodosForDate(parseDateString(assignedDate), true);

      const errorMessage = handleApiError(err);
      setError(errorMessage);
      throw new Error(errorMessage);
    } finally {
      decrementPendingMutations();
    }
  };

  const deleteTodo = async (
    id: number | null,
    isVirtual: boolean,
    recurringTodoId: number | null,
    instanceDate: string,
    deleteAllFuture?: boolean
  ): Promise<void> => {
    pendingMutationCountRef.current++;

    setTodos(prevTodos => {
      const newTodos = new Map(prevTodos);

      if (isVirtual && recurringTodoId) {
        if (deleteAllFuture) {
          newTodos.forEach((todoList, dateKey) => {
            const filteredList = todoList.filter(
              t =>
                !(
                  t.recurringTodoId === recurringTodoId &&
                  t.instanceDate >= instanceDate &&
                  !t.isCompleted
                )
            );
            if (filteredList.length === 0) {
              newTodos.delete(dateKey);
            } else {
              const renumbered = filteredList
                .sort((a, b) => a.position - b.position)
                .map((t, idx) => ({ ...t, position: idx + 1 }));
              newTodos.set(dateKey, renumbered);
            }
          });
        } else {
          const dateList = newTodos.get(instanceDate) || [];
          const filteredList = dateList.filter(
            t =>
              !(
                t.isVirtual &&
                t.recurringTodoId === recurringTodoId &&
                t.instanceDate === instanceDate
              )
          );
          if (filteredList.length === 0) {
            newTodos.delete(instanceDate);
          } else {
            const renumbered = filteredList
              .sort((a, b) => a.position - b.position)
              .map((t, idx) => ({ ...t, position: idx + 1 }));
            newTodos.set(instanceDate, renumbered);
          }
        }
      } else if (id != null) {
        let todoDateStr: string | null = null;
        prevTodos.forEach((todoList, dateKey) => {
          const foundTodo = todoList.find(t => t.id === id);
          if (foundTodo) {
            todoDateStr = dateKey;
          }
        });

        if (todoDateStr) {
          const dateList = newTodos.get(todoDateStr) || [];
          const filteredList = dateList.filter(t => t.id !== id);
          if (filteredList.length === 0) {
            newTodos.delete(todoDateStr);
          } else {
            const renumbered = filteredList
              .sort((a, b) => a.position - b.position)
              .map((t, idx) => ({ ...t, position: idx + 1 }));
            newTodos.set(todoDateStr, renumbered);
          }
        }
      }

      return newTodos;
    });

    setError(null);
    try {
      if (isVirtual && recurringTodoId) {
        await todoApi.deleteVirtualTodo(recurringTodoId, instanceDate, deleteAllFuture);
      } else if (id != null) {
        await todoApi.deleteTodo(id, deleteAllFuture);
      }
    } catch (err) {
      if (isVirtual) {
        await loadTodosForCurrentView(true);
      } else {
        await loadTodosForDate(parseDateString(instanceDate), true);
      }

      const errorMessage = handleApiError(err);
      setError(errorMessage);
      throw new Error(errorMessage);
    } finally {
      decrementPendingMutations();
    }
  };

  const moveTodo = async (todo: Todo, toDate: Date): Promise<void> => {
    const fromDateStr = todo.assignedDate;
    const toDateStr = formatDateForAPI(toDate);

    if (fromDateStr === toDateStr) return;

    pendingMutationCountRef.current++;

    try {
      setTodos(prevTodos => {
        const newTodos = new Map(prevTodos);

        const fromList = newTodos.get(fromDateStr) || [];
        const filteredFromList = fromList.filter(t => {
          if (todo.isVirtual) {
            return !(
              t.recurringTodoId === todo.recurringTodoId && t.instanceDate === todo.instanceDate
            );
          }
          return t.id !== todo.id;
        });

        const renumberedFromList = filteredFromList
          .sort((a, b) => a.position - b.position)
          .map((t, idx) => ({ ...t, position: idx + 1 }));
        newTodos.set(fromDateStr, renumberedFromList);

        const toList = [...(newTodos.get(toDateStr) || [])];

        let insertIndex = toList.findIndex(t => t.isCompleted);
        if (insertIndex === -1) insertIndex = toList.length;

        const movedTodo: Todo = {
          ...todo,
          assignedDate: toDateStr,
          isRolledOver: false,
          position: 0,
        };

        toList.splice(insertIndex, 0, movedTodo);

        const renumberedToList = toList.map((t, idx) => ({
          ...t,
          position: idx + 1,
        }));

        newTodos.set(toDateStr, renumberedToList);

        return newTodos;
      });

      let updatedTodo: Todo;
      if (todo.isVirtual && todo.recurringTodoId) {
        updatedTodo = await todoApi.updateVirtualTodoAssignedDate(
          todo.recurringTodoId,
          todo.instanceDate,
          toDateStr
        );
      } else {
        updatedTodo = await todoApi.updateTodoAssignedDate(todo.id!, toDateStr);
      }

      updateTodoInState(updatedTodo);
    } catch (err) {
      await Promise.all([
        loadTodosForDate(parseDateString(fromDateStr), true),
        loadTodosForDate(toDate, true),
      ]);

      const errorMessage = handleApiError(err);
      setError(errorMessage);
      throw new Error(errorMessage);
    } finally {
      decrementPendingMutations();
    }
  };

  const changeDate = (newDate: Date): void => {
    setSelectedDate(newDate);
  };

  const clearError = (): void => {
    setError(null);
  };

  const addTodoToState = (todo: Todo): void => {
    setTodos(prevTodos => {
      const newTodos = new Map(prevTodos);
      const dateKey = todo.assignedDate;
      const dateList = newTodos.get(dateKey) || [];
      newTodos.set(dateKey, [...dateList, todo]);
      return newTodos;
    });
  };

  const updateTodoInState = (todo: Todo): void => {
    setTodos(prevTodos => {
      const newTodos = new Map(prevTodos);
      const dateKey = todo.assignedDate;
      const dateList = newTodos.get(dateKey) || [];
      const updatedList = dateList.map(t => {
        if (t.id != null && todo.id != null && t.id === todo.id) {
          return todo;
        }

        if (
          t.recurringTodoId != null &&
          todo.recurringTodoId != null &&
          t.recurringTodoId === todo.recurringTodoId &&
          t.instanceDate === todo.instanceDate
        ) {
          return todo;
        }

        return t;
      });
      newTodos.set(dateKey, updatedList);
      return newTodos;
    });
  };

  const handleEvent = useCallback(
    (message: EventMessage): void => {
      if (message.type === EventType.TODOS_CHANGED) {
        if (message.data && typeof message.data === 'object') {
          const { date } = message.data;

          if (date) {
            if (viewModeRef.current === 1) {
              if (formatDateForAPI(selectedDateRef.current) === date) {
                loadTodosForDate(parseDateString(date), true);
              }
            } else {
              const dates = getDateRange(selectedDateRef.current, viewModeRef.current);
              const isVisible = dates.some(d => formatDateForAPI(d) === date);
              if (isVisible) {
                loadTodosForDate(parseDateString(date), true);
              }
            }
          }
        }
      } else if (message.type === EventType.RECURRING_CHANGED) {
        if (viewModeRef.current === 1) {
          loadTodosForDate(selectedDateRef.current, true);
        } else {
          const dates = getDateRange(selectedDateRef.current, viewModeRef.current);
          loadTodosForDateRange(dates[0], dates[dates.length - 1], true);
        }
      }
    },
    [parseDateString, loadTodosForDate, loadTodosForDateRange]
  );

  useEffect(() => {
    if (isAuthenticated) {
      loadTodosForCurrentView();
    }
  }, [selectedDate, viewMode, isAuthenticated, loadTodosForCurrentView]);

  useEffect(() => {
    if (!isAuthenticated) return;

    return eventService.subscribe(
      [EventType.TODOS_CHANGED, EventType.RECURRING_CHANGED],
      handleEvent
    );
  }, [isAuthenticated, handleEvent]);

  const value: TodoContextType = {
    todos,
    selectedDate,
    viewMode,
    isLoading,
    error,
    todoInMoveMode,
    loadTodosForDate,
    loadTodosForDateRange,
    createTodo,
    updateTodoText,
    updateTodoPosition,
    completeTodo,
    uncompleteTodo,
    deleteTodo,
    moveTodo,
    setTodoInMoveMode,
    setViewMode,
    changeDate,
    clearError,
  };

  return <TodoContext.Provider value={value}>{children}</TodoContext.Provider>;
};

export const useTodos = (): TodoContextType => {
  const context = useContext(TodoContext);
  if (context === undefined) {
    throw new Error('useTodos must be used within a TodoProvider');
  }
  return context;
};
