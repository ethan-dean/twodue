import { element } from '../core/element';
import { region, show } from '../core/regions';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import { userApi } from '../services/userApi';
import type { ImportFormat, ImportResponse, ImportStats } from '../types';
import { today } from '../utils/days';
import { settingButton, settingItem } from './setting';
import { Submission } from './submission';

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

const settingError = (submission: Submission): Node =>
  region(
    () => submission.error.read(),
    error => error && element('div', { class: 'setting-error' }, error)
  );

const exportSetting = (): Node[] => {
  const submission = new Submission();
  const isBusy = (): boolean => submission.isSubmitting.read();
  const exportData = (): void =>
    void submission.submit(async () => {
      const data = await userApi.exportData();
      download(`todue-export-${today()}.json`, JSON.stringify(data, null, 2));
    });
  return [
    settingItem(
      { label: 'Export Data', description: 'Download all your data as a JSON file' },
      settingButton(
        { onClick: exportData, disabled: isBusy },
        () => (isBusy() ? 'Exporting...' : 'Export'),
        show(
          () => !isBusy(),
          () => icon('download', 16)
        )
      )
    ),
    settingError(submission),
  ];
};

const importResult = (message: string, stats: ImportStats): HTMLElement => {
  const imported = STATS.filter(({ key }) => stats[key] > 0);
  const { warnings } = stats;
  return element(
    'div',
    { class: 'import-result' },
    element('div', { class: 'import-result-header' }, message),
    imported.length > 0 &&
      element(
        'div',
        { class: 'import-stats' },
        imported.map(({ key, label }) =>
          element('div', { class: 'import-stat' }, `${label}: ${stats[key]}`)
        )
      ),
    warnings.length > 0 &&
      element(
        'div',
        { class: 'import-warnings' },
        element('div', { class: 'import-warnings-header' }, 'Warnings:'),
        element(
          'ul',
          {},
          warnings.map(warning => element('li', {}, warning))
        )
      )
  );
};

const importControls = (
  submission: Submission,
  onFile: (format: ImportFormat, input: HTMLInputElement) => void
): HTMLElement => {
  const isBusy = (): boolean => submission.isSubmitting.read();
  const format = element(
    'select',
    { class: 'import-format-select', disabled: isBusy },
    element('option', { value: 'TEUXDEUX' }, 'TeuxDeux'),
    element('option', { value: 'TODUE' }, 'Todue (Backup)')
  );
  const input = element('input', {
    type: 'file',
    accept: '.json',
    style: { display: 'none' },
    on: { change: () => onFile(format.value as ImportFormat, input) },
  });
  return element(
    'div',
    { class: 'import-controls' },
    format,
    settingButton(
      { onClick: () => input.click(), disabled: isBusy },
      () => (isBusy() ? 'Importing...' : 'Import'),
      show(
        () => !isBusy(),
        () => icon('upload', 16)
      )
    ),
    input
  );
};

const importSetting = (): Node[] => {
  const submission = new Submission();
  const result = new State<ImportResponse | null>(null);
  const importFile = async (format: ImportFormat, input: HTMLInputElement): Promise<void> => {
    const file = input.files?.[0];
    if (!file) return;
    const text = await file.text();
    input.value = '';
    result.write(null);
    await submission.submit(async () => {
      const response = await userApi.importData(format, parseJsonPure(text));
      if (!response.success) throw new Error(response.message);
      result.write(response);
    });
  };
  return [
    settingItem(
      { label: 'Import Data', description: 'Import data from another app', isColumn: true },
      importControls(submission, (format, input) => void importFile(format, input))
    ),
    settingError(submission),
    region(
      () => result.read(),
      response => response?.stats && importResult(response.message, response.stats)
    ),
  ];
};

export const dataSettings = (): HTMLElement =>
  element(
    'div',
    { class: 'settings-group' },
    element('h3', {}, 'Data'),
    exportSetting(),
    importSetting()
  );
