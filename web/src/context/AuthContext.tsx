import React, { createContext, useContext, type ReactNode } from 'react';
import { useSession } from '../hooks/useSession';

type AuthContextType = ReturnType<typeof useSession>;

const AuthContext = createContext<AuthContextType | undefined>(undefined);

export const AuthProvider: React.FC<{ children: ReactNode }> = ({ children }) => (
  <AuthContext.Provider value={useSession()}>{children}</AuthContext.Provider>
);

export const useAuth = (): AuthContextType => {
  const context = useContext(AuthContext);
  if (context === undefined) {
    throw new Error('useAuth must be used within an AuthProvider');
  }
  return context;
};
