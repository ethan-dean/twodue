import { request } from './api';
import type { User, TodueExport, ImportFormat, ImportResponse } from '../types';

export const userApi = {
  getCurrentUser(): Promise<User> {
    return request('me');
  },

  updateTimezone(timezone: string): Promise<User> {
    return request('updateTimezone', { timezone });
  },

  updateAccentColor(accentColor: string | null): Promise<User> {
    return request('updateAccentColor', { accentColor });
  },

  exportData(): Promise<TodueExport> {
    return request('exportData');
  },

  importData(format: ImportFormat, data: unknown): Promise<ImportResponse> {
    return request('importData', { format, data });
  },
};
