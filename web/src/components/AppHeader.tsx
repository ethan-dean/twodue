import React, { type ReactNode } from 'react';
import { useNavigate } from 'react-router-dom';
import { Menu, User, X } from 'lucide-react';
import { classesPure } from '../utils/classes';

const TABS = [
  { label: 'Now', path: '/app' },
  { label: 'Later', path: '/later' },
  { label: 'Routines', path: '/routines' },
] as const;

interface AppHeaderProps {
  activePath: (typeof TABS)[number]['path'];
  children?: ReactNode;
  sidebar?: { isOpen: boolean; onToggle: () => void };
}

const AppHeader: React.FC<AppHeaderProps> = ({ activePath, children, sidebar }) => {
  const navigate = useNavigate();
  const SidebarIcon = sidebar?.isOpen ? X : Menu;

  return (
    <header className="app-header">
      <div className="header-content">
        {sidebar ? (
          <div className="header-left">
            <button className="btn-hamburger" onClick={sidebar.onToggle} title="Toggle sidebar">
              <SidebarIcon size={20} color="#ffffff" />
            </button>
            <h1>Todue</h1>
          </div>
        ) : (
          <h1>Todue</h1>
        )}
        <div className="header-right">
          {children}
          <div className="header-tabs">
            {TABS.map(({ label, path }) => (
              <button
                key={path}
                className={classesPure('header-tab', path === activePath && 'active')}
                onClick={() => path !== activePath && navigate(path)}
              >
                {label}
              </button>
            ))}
          </div>
          <div className="user-info">
            <button onClick={() => navigate('/settings')} className="btn-account" title="Settings">
              <User size={20} color="#ffffff" />
            </button>
          </div>
        </div>
      </div>
    </header>
  );
};

export default AppHeader;
