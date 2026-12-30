import React, { type FormEvent, type InputHTMLAttributes, type ReactNode } from 'react';

interface AuthFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'onChange'> {
  id: string;
  label: string;
  onChange: (value: string) => void;
}

export const AuthField: React.FC<AuthFieldProps> = ({ label, onChange, children, ...input }) => (
  <div className="form-group">
    <label htmlFor={input.id}>{label}</label>
    <input {...input} onChange={event => onChange(event.target.value)} />
    {children}
  </div>
);

interface AuthFormProps {
  className: string;
  error: string | null;
  isLoading: boolean;
  submitLabel: string;
  loadingLabel: string;
  onSubmit: () => void;
  children: ReactNode;
}

export const AuthForm: React.FC<AuthFormProps> = ({ className, error, isLoading, ...props }) => {
  const onSubmit = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    props.onSubmit();
  };

  return (
    <form onSubmit={onSubmit} className={className}>
      {error && (
        <div className="error-message" role="alert">
          {error}
        </div>
      )}
      {props.children}
      <button type="submit" className="btn-primary" disabled={isLoading}>
        {isLoading ? props.loadingLabel : props.submitLabel}
      </button>
    </form>
  );
};
