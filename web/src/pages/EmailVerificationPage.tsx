import React, { useEffect, useRef, useState } from 'react';
import { useNavigate, useSearchParams, Link } from 'react-router-dom';
import { errorMessagePure } from '../services/api';
import { authApi } from '../services/authApi';

const REDIRECT_DELAY_MS = 3_000;
const APP_LINK = 'todue://';
const IS_MOBILE = /iPhone|iPad|iPod|Android/i.test(navigator.userAgent);

const isAlreadyVerifiedPure = (message: string): boolean =>
  message.includes('already verified') || message.includes('already been used');

const Verified: React.FC = () => {
  const navigate = useNavigate();

  useEffect(() => {
    if (IS_MOBILE) {
      window.location.href = APP_LINK;
      return;
    }
    const timer = setTimeout(() => navigate('/login'), REDIRECT_DELAY_MS);
    return () => clearTimeout(timer);
  }, [navigate]);

  return (
    <div className="success-container">
      <div className="success-message" role="alert">
        Your email has been verified successfully!
      </div>
      <p>{IS_MOBILE ? 'Opening the Todue app...' : 'Redirecting to login page...'}</p>
      <Link to="/login" className={IS_MOBILE ? 'btn-secondary' : 'btn-primary'}>
        {IS_MOBILE ? 'Continue in browser instead' : 'Go to Login Now'}
      </Link>
    </div>
  );
};

const Failed: React.FC<{ message: string }> = ({ message }) => (
  <div className="error-container">
    <div className="error-message" role="alert">
      {message}
    </div>
    {isAlreadyVerifiedPure(message) ? (
      <Link to="/login" className="btn-primary">
        Go to Login
      </Link>
    ) : (
      <div className="verification-links">
        <Link to="/register" className="btn-primary">
          Back to Register
        </Link>
        <Link to="/login" className="btn-secondary">
          Go to Login
        </Link>
      </div>
    )}
  </div>
);

const EmailVerificationPage: React.FC = () => {
  const [searchParams] = useSearchParams();
  const token = searchParams.get('token');
  const [isVerified, setIsVerified] = useState(false);
  const [error, setError] = useState(token ? '' : 'Invalid verification link. No token provided.');
  const isRequested = useRef(false);

  useEffect(() => {
    if (!token || isRequested.current) return;
    isRequested.current = true;
    authApi
      .verifyEmail(token)
      .then(() => setIsVerified(true))
      .catch(failure => setError(errorMessagePure(failure)));
  }, [token]);

  return (
    <div className="email-verification-page">
      <div className="verification-container">
        <h1>Email Verification</h1>
        {!isVerified && !error && (
          <div className="verification-status">
            <p>Verifying your email address...</p>
          </div>
        )}
        {isVerified && <Verified />}
        {error && <Failed message={error} />}
      </div>
    </div>
  );
};

export default EmailVerificationPage;
