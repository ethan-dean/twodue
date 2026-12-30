import React, { useRef, useState, type ChangeEvent } from 'react';
import { Download, Upload } from 'lucide-react';
import { useSubmit } from '../hooks/useSubmit';
import { userApi } from '../services/userApi';
import type { ImportFormat, ImportResponse, ImportStats } from '../types';
import { formatDateForApiPure } from '../utils/dateUtils';
import { SettingButton, SettingItem } from './SettingItem';

const STATS = [
  { key: 'todosImported', label: 'Todos' },
  { key: 'recurringTodosImported', label: 'Recurring' },
  { key: 'laterListsImported', label: 'Lists' },
  { key: 'laterListTodosImported', label: 'List Items' },
  { key: 'routinesImported', label: 'Routines' },
  { key: 'routineStepsImported', label: 'Routine Steps' },
] as const;

const download = (name: string, content: string): void => {
  const url = URL.createObjectURL(new Blob([content], { type: 'application/json' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
};

const parseJsonPure = (text: string): unknown => {
  try {
    return JSON.parse(text);
  } catch {
    throw new Error('Invalid JSON file');
  }
};

const ExportSetting: React.FC = () => {
  const { isSubmitting, error, submit } = useSubmit();

  const exportData = (): Promise<void> =>
    submit(async () => {
      const data = await userApi.exportData();
      const name = `todue-export-${formatDateForApiPure(new Date())}.json`;
      download(name, JSON.stringify(data, null, 2));
    });

  return (
    <>
      <SettingItem label="Export Data" description="Download all your data as a JSON file">
        <SettingButton onClick={exportData} disabled={isSubmitting}>
          {isSubmitting ? 'Exporting...' : 'Export'}
          {!isSubmitting && <Download size={16} />}
        </SettingButton>
      </SettingItem>
      {error && <div className="setting-error">{error}</div>}
    </>
  );
};

const ImportResult: React.FC<{ message: string; stats: ImportStats }> = ({ message, stats }) => {
  const imported = STATS.filter(({ key }) => stats[key] > 0);
  return (
    <div className="import-result">
      <div className="import-result-header">{message}</div>
      {imported.length > 0 && (
        <div className="import-stats">
          {imported.map(({ key, label }) => (
            <div key={key} className="import-stat">
              {label}: {stats[key]}
            </div>
          ))}
        </div>
      )}
      {stats.warnings.length > 0 && (
        <div className="import-warnings">
          <div className="import-warnings-header">Warnings:</div>
          <ul>
            {stats.warnings.map((warning, index) => (
              <li key={index}>{warning}</li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
};

const ImportSetting: React.FC = () => {
  const [format, setFormat] = useState<ImportFormat>('TEUXDEUX');
  const [result, setResult] = useState<ImportResponse | null>(null);
  const { isSubmitting, error, submit } = useSubmit();
  const input = useRef<HTMLInputElement>(null);

  const importFile = async (event: ChangeEvent<HTMLInputElement>): Promise<void> => {
    const { files } = event.target;
    const file = files?.[0];
    if (!file) return;
    const text = await file.text();
    event.target.value = '';
    setResult(null);
    await submit(async () => {
      const response = await userApi.importData(format, parseJsonPure(text));
      if (!response.success) throw new Error(response.message);
      setResult(response);
    });
  };

  return (
    <>
      <SettingItem label="Import Data" description="Import data from another app" isColumn>
        <div className="import-controls">
          <select
            value={format}
            onChange={event => setFormat(event.target.value as ImportFormat)}
            className="import-format-select"
            disabled={isSubmitting}
          >
            <option value="TEUXDEUX">TeuxDeux</option>
            <option value="TODUE">Todue (Backup)</option>
          </select>
          <SettingButton onClick={() => input.current?.click()} disabled={isSubmitting}>
            {isSubmitting ? 'Importing...' : 'Import'}
            {!isSubmitting && <Upload size={16} />}
          </SettingButton>
          <input
            ref={input}
            type="file"
            accept=".json"
            onChange={importFile}
            style={{ display: 'none' }}
          />
        </div>
      </SettingItem>
      {error && <div className="setting-error">{error}</div>}
      {result?.stats && <ImportResult message={result.message} stats={result.stats} />}
    </>
  );
};

const DataSettings: React.FC = () => (
  <div className="settings-group">
    <h3>Data</h3>
    <ExportSetting />
    <ImportSetting />
  </div>
);

export default DataSettings;
