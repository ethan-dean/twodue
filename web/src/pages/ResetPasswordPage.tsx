import React, { useEffect, useState } from 'react';
import { useNavigate, useSearchParams, Link } from 'react-router-dom';
import { AuthForm } from '../components/AuthForm';
import NewPasswordFields from '../components/NewPasswordFields';
import { useSubmit } from '../hooks/useSubmit';
import { authApi } from '../services/authApi';
import { newPasswordErrorPure } from '../utils/validation';

const REDIRECT_DELAY_MS = 2_000;

const ResetForm: React.FC<{ token: string; onReset: () => void }> = ({ token, onReset }) => {
  const { isSubmitting, error, setError, submit } = useSubmit();
  const [password, setPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');

  const onSubmit = (): void => {
    const invalid = newPasswordErrorPure(password, confirmation);
    setError(invalid);
    if (invalid) return;
    void submit(async () => {
      await authApi.resetPassword(token, password);
      onReset();
    });
  };

  return (
    <>
      <p className="instruction-text">Please enter your new password below.</p>
      <AuthForm
        className="reset-password-form"
        error={error}
        isLoading={isSubmitting}
        submitLabel="Reset Password"
        loadingLabel="Resetting..."
        onSubmit={onSubmit}
      >
        <NewPasswordFields
          label="New Password"
          placeholder="Enter new password"
          confirmPlaceholder="Confirm new password"
          password={password}
          confirmation={confirmation}
          isLoading={isSubmitting}
          autoFocus
          onPassword={setPassword}
          onConfirmation={setConfirmation}
        />
      </AuthForm>
      <div className="reset-password-links">
        <Link to="/login">Back to Sign In</Link>
      </div>
    </>
  );
};

const ResetSuccess: React.FC = () => {
  const navigate = useNavigate();

  useEffect(() => {
    const timer = setTimeout(() => navigate('/login'), REDIRECT_DELAY_MS);
    return () => clearTimeout(timer);
  }, [navigate]);

  return (
    <div className="success-message">
      <p>Your password has been reset successfully!</p>
      <p>Redirecting to sign in...</p>
    </div>
  );
};

const MissingToken: React.FC = () => (
  <>
    <div className="error-message" role="alert">
      Invalid or missing reset token. Please request a new password reset.
    </div>
    <Link to="/forgot-password" className="btn-primary">
      Request New Reset Link
    </Link>
  </>
);

const ResetPasswordPage: React.FC = () => {
  const [searchParams] = useSearchParams();
  const [isReset, setIsReset] = useState(false);
  const token = searchParams.get('token');
  const form = token ? (
    <ResetForm token={token} onReset={() => setIsReset(true)} />
  ) : (
    <MissingToken />
  );

  return (
    <div className="reset-password-page">
      <div className="reset-password-container">
        <h1>Reset Your Password</h1>
        {isReset ? <ResetSuccess /> : form}
      </div>
    </div>
  );
};

export default ResetPasswordPage;
