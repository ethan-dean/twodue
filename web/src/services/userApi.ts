import { request } from './api';
import type { User, TodueExport, ImportFormat, ImportResponse } from '../types';

const USER_FIELDS = 'id email timezone accentColor createdAt updatedAt';
const STATS_FIELDS = `
  todosImported recurringTodosImported laterListsImported laterListTodosImported
  routinesImported routineStepsImported skipRecurringImported warnings
`;

export const userApi = {
  getCurrentUser(): Promise<User> {
    return request(
      'me',
      `
      query {
        me {
          ${USER_FIELDS}
        }
      }
    `
    );
  },

  updateTimezone(timezone: string): Promise<User> {
    return request(
      'updateTimezone',
      `
      mutation ($timezone: String!) {
        updateTimezone(timezone: $timezone) {
          ${USER_FIELDS}
        }
      }
    `,
      { timezone }
    );
  },

  updateAccentColor(accentColor: string | null): Promise<User> {
    return request(
      'updateAccentColor',
      `
      mutation ($accentColor: String) {
        updateAccentColor(accentColor: $accentColor) {
          ${USER_FIELDS}
        }
      }
    `,
      { accentColor }
    );
  },

  exportData(): Promise<TodueExport> {
    return request(
      'exportData',
      `
      query {
        exportData
      }
    `
    );
  },

  importData(format: ImportFormat, data: unknown): Promise<ImportResponse> {
    return request(
      'importData',
      `
      mutation ($format: ImportFormat!, $data: JSON!) {
        importData(format: $format, data: $data) {
          success message
          stats {
            ${STATS_FIELDS}
          }
        }
      }
    `,
      { format, data }
    );
  },
};
