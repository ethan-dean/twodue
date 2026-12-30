import React from 'react';

const ErrorBanner: React.FC<{ error: string | null }> = ({ error }) =>
  error && (
    <div className="error-banner" role="alert">
      {error}
    </div>
  );

export default ErrorBanner;
