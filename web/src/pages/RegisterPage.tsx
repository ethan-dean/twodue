import React, { useState } from 'react';
import { Link } from 'react-router-dom';
import { AuthField, AuthForm } from '../components/AuthForm';
import NewPasswordFields from '../components/NewPasswordFields';
import { useSubmit } from '../hooks/useSubmit';
import { authApi } from '../services/authApi';
import { emailErrorPure, newPasswordErrorPure } from '../utils/validation';

const RegisterForm: React.FC<{ onRegistered: (message: string) => void }> = ({ onRegistered }) => {
  const { isSubmitting, error, setError, submit } = useSubmit();
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');

  const onSubmit = (): void => {
    const invalid = emailErrorPure(email) || newPasswordErrorPure(password, confirmation);
    setError(invalid);
    if (invalid) return;
    void submit(async () => {
      const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
      onRegistered((await authApi.register(email, password, timezone)).message);
    });
  };

  return (
    <AuthForm
      className="register-form"
      error={error}
      isLoading={isSubmitting}
      submitLabel="Create Account"
      loadingLabel="Creating account..."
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
      <NewPasswordFields
        label="Password"
        placeholder="Enter your password"
        confirmPlaceholder="Confirm your password"
        password={password}
        confirmation={confirmation}
        isLoading={isSubmitting}
        onPassword={setPassword}
        onConfirmation={setConfirmation}
      />
    </AuthForm>
  );
};

const RegisterPage: React.FC = () => {
  const [message, setMessage] = useState('');

  return (
    <div className="register-page">
      <div className="register-container">
        <h1>Create Your Todue Account</h1>
        {message ? (
          <div className="success-container">
            <div className="success-message" role="alert">
              {message}
            </div>
            <p>Please check your email inbox (and spam folder) for the verification link.</p>
            <Link to="/login" className="btn-primary">
              Go to Login
            </Link>
          </div>
        ) : (
          <>
            <RegisterForm onRegistered={setMessage} />
            <div className="register-links">
              <p>
                Already have an account? <Link to="/login">Sign in</Link>
              </p>
            </div>
          </>
        )}
      </div>
    </div>
  );
};

export default RegisterPage;
