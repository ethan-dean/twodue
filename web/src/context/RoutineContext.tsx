import React, { createContext, useContext, type ReactNode } from 'react';
import { useExecutionChanges } from '../hooks/useExecutionChanges';
import { useRoutineChanges, useStepChanges } from '../hooks/useRoutineChanges';
import { useRoutineData, type RoutineData } from '../hooks/useRoutineData';
import { useAuth } from './AuthContext';

type RoutineContextType = RoutineData &
  ReturnType<typeof useRoutineChanges> &
  ReturnType<typeof useStepChanges> &
  ReturnType<typeof useExecutionChanges>;

const RoutineContext = createContext<RoutineContextType | undefined>(undefined);

export const RoutineProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const { isAuthenticated } = useAuth();
  const data = useRoutineData(isAuthenticated);
  const routineChanges = useRoutineChanges(data);
  const stepChanges = useStepChanges(data);
  const executionChanges = useExecutionChanges(data);
  const value = { ...data, ...routineChanges, ...stepChanges, ...executionChanges };

  return <RoutineContext.Provider value={value}>{children}</RoutineContext.Provider>;
};

export const useRoutines = (): RoutineContextType => {
  const context = useContext(RoutineContext);
  if (context === undefined) {
    throw new Error('useRoutines must be used within a RoutineProvider');
  }
  return context;
};
