import React, { createContext, useContext, useState, type ReactNode } from 'react';
import { useTodoChanges } from '../hooks/useTodoChanges';
import { useTodoData } from '../hooks/useTodoData';
import { useTodoView } from '../hooks/useTodoView';
import type { Todo } from '../types';
import type { Todos } from '../utils/todoState';
import { useAuth } from './AuthContext';

type TodoContextType = ReturnType<typeof useTodoView> &
  ReturnType<typeof useTodoChanges> & {
    todos: Todos;
    isLoading: boolean;
    error: string | null;
    todoInMoveMode: Todo | null;
    setTodoInMoveMode: (todo: Todo | null) => void;
  };

const TodoContext = createContext<TodoContextType | undefined>(undefined);

export const TodoProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const { isAuthenticated } = useAuth();
  const view = useTodoView();
  const data = useTodoData(isAuthenticated, view.selectedDate, view.viewMode);
  const changes = useTodoChanges(data);
  const [todoInMoveMode, setTodoInMoveMode] = useState<Todo | null>(null);
  const { todos, isLoading, error } = data;

  const value: TodoContextType = {
    ...view,
    ...changes,
    todos,
    isLoading,
    error,
    todoInMoveMode,
    setTodoInMoveMode,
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
