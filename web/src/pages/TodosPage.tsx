import React, { useEffect } from 'react';
import AppHeader from '../components/AppHeader';
import DateNavigator from '../components/DateNavigator';
import ErrorBanner from '../components/ErrorBanner';
import Loading from '../components/Loading';
import MobileDateCarousel from '../components/MobileDateCarousel';
import TodoDays from '../components/TodoDays';
import { useTodos } from '../context/TodoContext';
import { useIsMobile } from '../hooks/useIsMobile';

const TodosPage: React.FC = () => {
  const { viewMode, setViewMode, isLoading, error } = useTodos();
  const isMobile = useIsMobile();

  useEffect(() => {
    if (isMobile && viewMode !== 1) setViewMode(1);
  }, [isMobile, viewMode, setViewMode]);

  return (
    <div className="todos-page">
      <AppHeader activePath="/app">{!isMobile && <DateNavigator />}</AppHeader>
      <main className="app-main">
        {isMobile && <MobileDateCarousel />}
        <ErrorBanner error={error} />
        {isLoading ? (
          <Loading text="Loading todos..." />
        ) : (
          <div className="todos-container">
            <TodoDays />
          </div>
        )}
      </main>
    </div>
  );
};

export default TodosPage;
