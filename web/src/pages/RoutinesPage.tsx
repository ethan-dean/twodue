import React, { useEffect } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import CollectionPage, { type CollectionText } from '../components/CollectionPage';
import Loading from '../components/Loading';
import RoutineDetailView from '../components/RoutineDetailView';
import SidebarRoutineItem from '../components/SidebarRoutineItem';
import { useRoutines } from '../context/RoutineContext';
import { useSelectedId } from '../hooks/useSelectedId';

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

const RoutinesPage: React.FC = () => {
  const { routineId } = useParams<{ routineId: string }>();
  const navigate = useNavigate();
  const { routines, routineDetails, isLoading, error, ...changes } = useRoutines();
  const { createRoutine, loadRoutineDetail } = changes;
  const ids = routines.map(routine => routine.id);
  const selectedId = useSelectedId(ids, routineId, TEXT.path, LAST_VIEWED_ROUTINE_KEY);
  const selected = selectedId === null ? undefined : routineDetails.get(selectedId);
  const isMissing = selected === undefined;

  useEffect(() => {
    if (selectedId !== null && isMissing) void loadRoutineDetail(selectedId);
  }, [selectedId, isMissing, loadRoutineDetail]);

  const open = (id: number): void => {
    navigate(`${TEXT.path}/${id}`, { replace: true });
  };

  return (
    <CollectionPage
      text={TEXT}
      isEmpty={routines.length === 0}
      isLoading={isLoading}
      error={error}
      onCreate={async name => open((await createRoutine(name)).id)}
      renderItems={closeSidebar =>
        routines.map(routine => (
          <SidebarRoutineItem
            key={routine.id}
            routine={routine}
            isSelected={selectedId === routine.id}
            onSelect={() => {
              open(routine.id);
              closeSidebar();
            }}
          />
        ))
      }
    >
      {selected && <RoutineDetailView key={selected.id} routine={selected} />}
      {isMissing && isLoading && <Loading />}
    </CollectionPage>
  );
};

export default RoutinesPage;
