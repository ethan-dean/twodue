import { useEffect, useState } from 'react';
import { authApi } from '../services/authApi';
import { eventService } from '../services/eventService';
import { userApi } from '../services/userApi';
import type { User } from '../types';

const storeUser = (user: User): void => {
  localStorage.setItem('user', JSON.stringify(user));
  if (user.accentColor) localStorage.setItem('accentColor', user.accentColor);
};

const storedSession = (): { token: string; user: User } | null => {
  const token = localStorage.getItem('token');
  const user = localStorage.getItem('user');
  return token && user ? { token, user: JSON.parse(user) } : null;
};

export const useSession = () => {
  const [session, setSession] = useState(storedSession);
  const [isLoading, setIsLoading] = useState(session !== null);
  const token = session?.token ?? null;

  useEffect(() => {
    if (!token) return;
    eventService.connect(token);
    userApi
      .getCurrentUser()
      .then(user => {
        storeUser(user);
        setSession(current => (current?.token === token ? { token, user } : current));
      })
      .catch(failure => console.error('Failed to load the current user:', failure))
      .finally(() => setIsLoading(false));
  }, [token]);

  const login = async (email: string, password: string): Promise<void> => {
    const response = await authApi.login(email, password);
    localStorage.setItem('token', response.token);
    storeUser(response.user);
    setSession(response);
  };

  const logout = (): void => {
    localStorage.removeItem('token');
    localStorage.removeItem('user');
    eventService.disconnect();
    setSession(null);
  };

  return {
    user: session?.user ?? null,
    isAuthenticated: session !== null,
    isLoading,
    login,
    logout,
  };
};
