import React from 'react';
import { AuthField } from './AuthForm';
import PasswordRequirements from './PasswordRequirements';

interface NewPasswordFieldsProps {
  label: string;
  placeholder: string;
  confirmPlaceholder: string;
  password: string;
  confirmation: string;
  isLoading: boolean;
  autoFocus?: boolean;
  onPassword: (password: string) => void;
  onConfirmation: (confirmation: string) => void;
}

const NewPasswordFields: React.FC<NewPasswordFieldsProps> = props => (
  <>
    <AuthField
      id="password"
      label={props.label}
      type="password"
      value={props.password}
      onChange={props.onPassword}
      placeholder={props.placeholder}
      disabled={props.isLoading}
      autoComplete="new-password"
      autoFocus={props.autoFocus}
    >
      {props.password && <PasswordRequirements password={props.password} />}
    </AuthField>
    <AuthField
      id="confirmPassword"
      label="Confirm Password"
      type="password"
      value={props.confirmation}
      onChange={props.onConfirmation}
      placeholder={props.confirmPlaceholder}
      disabled={props.isLoading}
      autoComplete="new-password"
    />
  </>
);

export default NewPasswordFields;
