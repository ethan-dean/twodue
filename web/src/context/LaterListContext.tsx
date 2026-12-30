import React, { createContext, useContext, type ReactNode } from 'react';
import { useItemChanges, useListChanges } from '../hooks/useListChanges';
import { useListData, type ListData } from '../hooks/useListData';
import { useAuth } from './AuthContext';

type LaterListContextType = Pick<
  ListData,
  'lists' | 'todos' | 'isLoading' | 'error' | 'setCurrentListId'
> &
  ReturnType<typeof useListChanges> &
  ReturnType<typeof useItemChanges>;

const LaterListContext = createContext<LaterListContextType | undefined>(undefined);

export const LaterListProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const { isAuthenticated } = useAuth();
  const data = useListData(isAuthenticated);
  const listChanges = useListChanges(data);
  const itemChanges = useItemChanges(data);
  const { lists, todos, isLoading, error, setCurrentListId } = data;

  const value: LaterListContextType = {
    ...listChanges,
    ...itemChanges,
    lists,
    todos,
    isLoading,
    error,
    setCurrentListId,
  };

  return <LaterListContext.Provider value={value}>{children}</LaterListContext.Provider>;
};

export const useLaterLists = (): LaterListContextType => {
  const context = useContext(LaterListContext);
  if (context === undefined) {
    throw new Error('useLaterLists must be used within a LaterListProvider');
  }
  return context;
};
