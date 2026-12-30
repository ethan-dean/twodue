import React, { useState } from 'react';
import { useNavigate, Link } from 'react-router-dom';
import { AuthField, AuthForm } from '../components/AuthForm';
import { useAuth } from '../context/AuthContext';
import { useSubmit } from '../hooks/useSubmit';
import { emailErrorPure } from '../utils/validation';

const LoginPage: React.FC = () => {
  const navigate = useNavigate();
  const { login } = useAuth();
  const { isSubmitting, error, setError, submit } = useSubmit();
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');

  const onSubmit = (): void => {
    const invalid = emailErrorPure(email) || (password ? '' : 'Password is required');
    setError(invalid);
    if (invalid) return;
    void submit(async () => {
      await login(email, password);
      navigate('/app');
    });
  };

  return (
    <div className="login-page">
      <div className="login-container">
        <h1>Sign In to Todue</h1>
        <AuthForm
          className="login-form"
          error={error}
          isLoading={isSubmitting}
          submitLabel="Sign In"
          loadingLabel="Signing in..."
          onSubmit={onSubmit}
        >
          <AuthField
            id="email"
            label="Email"
            type="email"
            value={email}
            onChange={setEmail}
            placeholder="Enter your email"
            disabled={isSubmitting}
            autoComplete="email"
            autoFocus
          />
          <AuthField
            id="password"
            label="Password"
            type="password"
            value={password}
            onChange={setPassword}
            placeholder="Enter your password"
            disabled={isSubmitting}
            autoComplete="current-password"
          />
        </AuthForm>
        <div className="login-links">
          <Link to="/forgot-password">Forgot password?</Link>
          <p>
            Don't have an account? <Link to="/register">Sign up</Link>
          </p>
        </div>
      </div>
    </div>
  );
};

export default LoginPage;
