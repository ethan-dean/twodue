import React from 'react';
import { BrowserRouter, Routes, Route, Navigate } from 'react-router-dom';
import { ThemeProvider } from './context/ThemeContext';
import { AuthProvider } from './context/AuthContext';
import { TodoProvider } from './context/TodoContext';
import { LaterListProvider } from './context/LaterListContext';
import { RoutineProvider } from './context/RoutineContext';
import ProtectedRoute from './components/ProtectedRoute';
import RoutinePromptModal from './components/RoutinePromptModal';
import LoginPage from './pages/LoginPage';
import RegisterPage from './pages/RegisterPage';
import ForgotPasswordPage from './pages/ForgotPasswordPage';
import ResetPasswordPage from './pages/ResetPasswordPage';
import EmailVerificationPage from './pages/EmailVerificationPage';
import LandingPage from './pages/LandingPage';
import TodosPage from './pages/TodosPage';
import SettingsPage from './pages/SettingsPage';
import LaterListsPage from './pages/LaterListsPage';
import RoutinesPage from './pages/RoutinesPage';
import RoutineExecutionPage from './pages/RoutineExecutionPage';
import './App.css';

const Providers: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <ThemeProvider>
    <BrowserRouter>
      <AuthProvider>
        <TodoProvider>
          <LaterListProvider>
            <RoutineProvider>{children}</RoutineProvider>
          </LaterListProvider>
        </TodoProvider>
      </AuthProvider>
    </BrowserRouter>
  </ThemeProvider>
);

const App: React.FC = () => (
  <Providers>
    <RoutinePromptModal />
    <Routes>
      <Route path="/" element={<LandingPage />} />
      <Route path="/login" element={<LoginPage />} />
      <Route path="/register" element={<RegisterPage />} />
      <Route path="/forgot-password" element={<ForgotPasswordPage />} />
      <Route path="/reset-password" element={<ResetPasswordPage />} />
      <Route path="/verify-email" element={<EmailVerificationPage />} />
      <Route element={<ProtectedRoute />}>
        <Route path="/app" element={<TodosPage />} />
        <Route path="/later/:listId?" element={<LaterListsPage />} />
        <Route path="/settings" element={<SettingsPage />} />
        <Route path="/routines/:routineId?" element={<RoutinesPage />} />
        <Route path="/routines/:routineId/execute" element={<RoutineExecutionPage />} />
      </Route>
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  </Providers>
);

export default App;
