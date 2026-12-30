import { request } from './api';
import type { AuthResponse, RegistrationResponse } from '../types';

const USER_FIELDS = 'id email timezone accentColor createdAt updatedAt';

export const authApi = {
  register(email: string, password: string, timezone: string): Promise<RegistrationResponse> {
    return request(
      'register',
      `
      mutation ($email: String!, $password: String!, $timezone: String) {
        register(email: $email, password: $password, timezone: $timezone) {
          message email
        }
      }
    `,
      { email, password, timezone }
    );
  },

  login(email: string, password: string): Promise<AuthResponse> {
    return request(
      'login',
      `
      mutation ($email: String!, $password: String!) {
        login(email: $email, password: $password) {
          token
          user {
            ${USER_FIELDS}
          }
        }
      }
    `,
      { email, password }
    );
  },

  requestPasswordReset(email: string): Promise<{ message: string }> {
    return request(
      'requestPasswordReset',
      `
      mutation ($email: String!) {
        requestPasswordReset(email: $email) {
          message
        }
      }
    `,
      { email }
    );
  },

  resetPassword(token: string, newPassword: string): Promise<{ message: string }> {
    return request(
      'resetPassword',
      `
      mutation ($token: String!, $newPassword: String!) {
        resetPassword(token: $token, newPassword: $newPassword) {
          message
        }
      }
    `,
      { token, newPassword }
    );
  },

  verifyEmail(token: string): Promise<{ message: string }> {
    return request(
      'verifyEmail',
      `
      mutation ($token: String!) {
        verifyEmail(token: $token) {
          message
        }
      }
    `,
      { token }
    );
  },
};
