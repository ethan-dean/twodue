import { request } from './api';
import type { AuthResponse, RegistrationResponse } from '../types';

export const authApi = {
  register(email: string, password: string, timezone: string): Promise<RegistrationResponse> {
    return request('register', { email, password, timezone });
  },

  login(email: string, password: string): Promise<AuthResponse> {
    return request('login', { email, password });
  },

  requestPasswordReset(email: string): Promise<{ message: string }> {
    return request('requestPasswordReset', { email });
  },

  resetPassword(token: string, newPassword: string): Promise<{ message: string }> {
    return request('resetPassword', { token, newPassword });
  },

  verifyEmail(token: string): Promise<{ message: string }> {
    return request('verifyEmail', { token });
  },
};
