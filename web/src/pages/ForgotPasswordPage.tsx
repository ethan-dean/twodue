import React, { useState } from 'react';
import { Link } from 'react-router-dom';
import { AuthField, AuthForm } from '../components/AuthForm';
import { useSubmit } from '../hooks/useSubmit';
import { authApi } from '../services/authApi';
import { emailErrorPure } from '../utils/validation';

const RequestForm: React.FC<{ onRequested: () => void }> = ({ onRequested }) => {
  const { isSubmitting, error, setError, submit } = useSubmit();
  const [email, setEmail] = useState('');

  const onSubmit = (): void => {
    const invalid = emailErrorPure(email);
    setError(invalid);
    if (invalid) return;
    void submit(async () => {
      await authApi.requestPasswordReset(email);
      onRequested();
    });
  };

  return (
    <>
      <p className="instruction-text">
        Enter your email address and we'll send you a link to reset your password.
      </p>
      <AuthForm
        className="forgot-password-form"
        error={error}
        isLoading={isSubmitting}
        submitLabel="Send Reset Link"
        loadingLabel="Sending..."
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
      </AuthForm>
      <div className="forgot-password-links">
        <Link to="/login">Back to Sign In</Link>
      </div>
    </>
  );
};

const ForgotPasswordPage: React.FC = () => {
  const [isRequested, setIsRequested] = useState(false);

  return (
    <div className="forgot-password-page">
      <div className="forgot-password-container">
        <h1>Reset Your Password</h1>
        {isRequested ? (
          <div className="success-message">
            <p>
              If an account exists with that email address, you will receive a password reset link
              shortly.
            </p>
            <p>Please check your email and follow the instructions.</p>
            <Link to="/login" className="btn-primary">
              Return to Sign In
            </Link>
          </div>
        ) : (
          <RequestForm onRequested={() => setIsRequested(true)} />
        )}
      </div>
    </div>
  );
};

export default ForgotPasswordPage;
