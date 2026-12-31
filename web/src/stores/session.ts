import { State } from '../core/state';
import { authApi } from '../services/authApi';
import { eventService } from '../services/eventService';
import { userApi } from '../services/userApi';
import type { User } from '../types';

interface Session {
  token: string;
  user: User;
}

const storedSession = (): Session | null => {
  const token = localStorage.getItem('token');
  const user = localStorage.getItem('user');
  return token && user ? { token, user: JSON.parse(user) } : null;
};

const storeUser = (user: User): void => {
  localStorage.setItem('user', JSON.stringify(user));
  if (user.accentColor) localStorage.setItem('accentColor', user.accentColor);
};

class SessionStore {
  readonly current = new State(storedSession());
  readonly isLoading = new State(this.current.read() !== null);
  private onStart: () => void = () => undefined;
  private onEnd: () => void = () => undefined;

  isSignedIn(): boolean {
    return this.current.read() !== null;
  }

  user(): User | null {
    return this.current.read()?.user ?? null;
  }

  start(onStart: () => void, onEnd: () => void): void {
    this.onStart = onStart;
    this.onEnd = onEnd;
    const session = this.current.read();
    if (session) this.begin(session.token);
  }

  async login(email: string, password: string): Promise<void> {
    const session = await authApi.login(email, password);
    localStorage.setItem('token', session.token);
    storeUser(session.user);
    this.current.write(session);
    this.begin(session.token);
  }

  logout(): void {
    localStorage.removeItem('token');
    localStorage.removeItem('user');
    eventService.disconnect();
    this.current.write(null);
    this.onEnd();
  }

  private begin(token: string): void {
    eventService.connect(token);
    this.onStart();
    void this.refresh(token);
  }

  private async refresh(token: string): Promise<void> {
    try {
      const user = await userApi.getCurrentUser();
      if (this.current.read()?.token !== token) return;
      storeUser(user);
      this.current.write({ token, user });
    } catch (failure) {
      console.error('Failed to load the current user:', failure);
    } finally {
      this.isLoading.write(false);
    }
  }
}

export const session = new SessionStore();
