import React, { useState, type ReactNode } from 'react';
import { Plus } from 'lucide-react';
import { classesPure } from '../utils/classes';
import AppHeader from './AppHeader';
import CreateModal, { type CreateModalText } from './CreateModal';
import ErrorBanner from './ErrorBanner';
import Loading from './Loading';

export interface CollectionText {
  path: '/later' | '/routines';
  classes: { page: string; sidebar: string; items: string; main: string; empty: string };
  title: string;
  addTitle: string;
  sidebarEmpty: string;
  emptyTitle: string;
  emptyDescription: string;
  emptyButton: string;
  create: CreateModalText;
}

interface CollectionPageProps {
  text: CollectionText;
  isEmpty: boolean;
  isLoading: boolean;
  error: string | null;
  onCreate: (name: string) => Promise<void>;
  renderItems: (closeSidebar: () => void) => ReactNode;
  children: ReactNode;
}

const Sidebar: React.FC<{
  text: CollectionText;
  isOpen: boolean;
  onClose: () => void;
  onAdd: () => void;
  children: ReactNode;
}> = ({ text, isOpen, onClose, onAdd, children }) => (
  <>
    {isOpen && <div className="sidebar-backdrop" onClick={onClose} />}
    <aside className={classesPure(text.classes.sidebar, isOpen && 'open')}>
      <div className="sidebar-header">
        <h2>{text.title}</h2>
        <button className="btn-sidebar-add" onClick={onAdd} title={text.addTitle}>
          <Plus size={18} />
        </button>
      </div>
      <div className={text.classes.items}>{children}</div>
    </aside>
  </>
);

const EmptyState: React.FC<{ text: CollectionText; onAdd: () => void }> = ({ text, onAdd }) => (
  <div className={text.classes.empty}>
    <h2>{text.emptyTitle}</h2>
    <p>{text.emptyDescription}</p>
    <button className="btn-primary" onClick={onAdd}>
      <Plus size={18} />
      {text.emptyButton}
    </button>
  </div>
);

const CollectionPage: React.FC<CollectionPageProps> = ({ text, isEmpty, isLoading, ...props }) => {
  const [isSidebarOpen, setIsSidebarOpen] = useState(false);
  const [isCreating, setIsCreating] = useState(false);
  const closeSidebar = (): void => setIsSidebarOpen(false);
  const add = (): void => setIsCreating(true);

  const create = async (name: string): Promise<void> => {
    await props.onCreate(name);
    closeSidebar();
  };

  const sidebar = { isOpen: isSidebarOpen, onToggle: () => setIsSidebarOpen(!isSidebarOpen) };
  const emptyItems = isLoading ? (
    <div className="sidebar-loading">Loading...</div>
  ) : (
    <div className="sidebar-empty">{text.sidebarEmpty}</div>
  );
  const emptyMain = isLoading ? <Loading /> : <EmptyState text={text} onAdd={add} />;

  return (
    <div className={text.classes.page}>
      <AppHeader activePath={text.path} sidebar={sidebar} />
      <div className="sidebar-layout">
        <Sidebar text={text} isOpen={isSidebarOpen} onClose={closeSidebar} onAdd={add}>
          {isEmpty ? emptyItems : props.renderItems(closeSidebar)}
        </Sidebar>
        <main className={text.classes.main}>
          <ErrorBanner error={props.error} />
          {isEmpty ? emptyMain : props.children}
        </main>
      </div>
      {isCreating && (
        <CreateModal text={text.create} onClose={() => setIsCreating(false)} onCreate={create} />
      )}
    </div>
  );
};

export default CollectionPage;
