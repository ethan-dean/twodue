import React, { useEffect } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import CollectionPage, { type CollectionText } from '../components/CollectionPage';
import LaterListTodoList from '../components/LaterListTodoList';
import SidebarListItem from '../components/SidebarListItem';
import { useLaterLists } from '../context/LaterListContext';
import { useSelectedId } from '../hooks/useSelectedId';

const LAST_VIEWED_LIST_KEY = 'todue_last_viewed_list';

const TEXT: CollectionText = {
  path: '/later',
  classes: {
    page: 'later-lists-page',
    sidebar: 'lists-sidebar',
    items: 'sidebar-list-container',
    main: 'lists-main-content',
    empty: 'lists-empty-state',
  },
  title: 'Your Lists',
  addTitle: 'New list',
  sidebarEmpty: 'No lists yet',
  emptyTitle: 'Create a list to get started',
  emptyDescription: 'Organize your future tasks in lists',
  emptyButton: 'Create Your First List',
  create: {
    title: 'Create New List',
    label: 'List Name',
    placeholder: 'e.g., Movies to Watch',
    lengthMax: 100,
  },
};

const LaterListsPage: React.FC = () => {
  const { listId } = useParams<{ listId: string }>();
  const navigate = useNavigate();
  const { lists, todos, setCurrentListId, isLoading, error, createList } = useLaterLists();
  const ids = lists.map(list => list.id);
  const selectedId = useSelectedId(ids, listId, TEXT.path, LAST_VIEWED_LIST_KEY);
  const selected = lists.find(list => list.id === selectedId);

  useEffect(() => setCurrentListId(selectedId), [selectedId, setCurrentListId]);

  const open = (id: number): void => {
    navigate(`${TEXT.path}/${id}`, { replace: true });
  };

  return (
    <CollectionPage
      text={TEXT}
      isEmpty={lists.length === 0}
      isLoading={isLoading}
      error={error}
      onCreate={async name => open((await createList(name)).id)}
      renderItems={closeSidebar =>
        lists.map(list => (
          <SidebarListItem
            key={list.id}
            list={list}
            isSelected={selectedId === list.id}
            onSelect={() => {
              open(list.id);
              closeSidebar();
            }}
          />
        ))
      }
    >
      {selected && (
        <div key={selected.id} className="list-detail-container">
          <h2 className="list-detail-title">{selected.listName}</h2>
          <LaterListTodoList listId={selected.id} todos={todos.get(selected.id) ?? []} />
        </div>
      )}
    </CollectionPage>
  );
};

export default LaterListsPage;
