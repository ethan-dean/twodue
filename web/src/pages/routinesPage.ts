import { collectionPage, selectedIdOf, type CollectionText } from '../components/collectionPage';
import { routineDetail } from '../components/routineDetail';
import { sidebarRoutine } from '../components/sidebarRows';
import { loading } from '../components/status';
import { each, region, show } from '../core/regions';
import { derived, watch } from '../core/state';
import { routineStore } from '../stores/routineStore';
import type { Routine } from '../types';

const LAST_VIEWED_ROUTINE_KEY = 'todue_last_viewed_routine';

const TEXT: CollectionText = {
  path: '/routines',
  classes: {
    page: 'routines-page-sidebar',
    sidebar: 'routines-sidebar',
    items: 'sidebar-routine-container',
    main: 'routines-main-content-sidebar',
    empty: 'routines-empty-state',
  },
  title: 'Your Routines',
  addTitle: 'New routine',
  sidebarEmpty: 'No routines yet',
  emptyTitle: 'Create a routine to get started',
  emptyDescription: 'Track repeatable checklists like morning routines or workout plans.',
  emptyButton: 'Create Your First Routine',
  create: {
    title: 'Create New Routine',
    label: 'Routine Name',
    placeholder: 'e.g., Morning Routine',
    lengthMax: 255,
  },
};

export const routinesPage = (): HTMLElement => {
  const routines = derived(() => routineStore.state().routines);
  const selected = selectedIdOf(TEXT.path, LAST_VIEWED_ROUTINE_KEY, () =>
    routines().map(({ id }) => id)
  );
  const missing = derived(() => {
    const id = selected();
    return id !== null && !routineStore.state().details.has(id) ? id : null;
  });
  watch(missing, id => id !== null && routineStore.loadDetail(id));
  const isLoading = (): boolean => routineStore.isLoading.read();

  return collectionPage({
    text: TEXT,
    isEmpty: () => routines().length === 0,
    isLoading,
    error: () => routineStore.error.read(),
    create: name => routineStore.create(name),
    items: open =>
      each<Routine>(
        routines,
        routine => routine.id,
        routine =>
          sidebarRoutine({
            item: () => routine.read(),
            isSelected: () => selected() === routine.read().id,
            onOpen: () => open(routine.read().id),
          })
      ),
    main: () => [
      region(
        () => (missing() === null ? selected() : null),
        id => id !== null && routineDetail(id)
      ),
      show(
        () => missing() !== null && isLoading(),
        () => loading()
      ),
    ],
  });
};
