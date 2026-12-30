import type { FC } from 'react';
import { PASSWORD_REQUIREMENTS } from '../utils/validation';
import '../styles/PasswordRequirements.css';

const PasswordRequirements: FC<{ password: string }> = ({ password }) => (
  <div className="password-requirements">
    <p className="requirements-title">Password must contain:</p>
    <ul className="requirements-list">
      {PASSWORD_REQUIREMENTS.map(({ label, isMetPure }) => {
        const isMet = isMetPure(password);
        return (
          <li key={label} className={`requirement-item ${isMet ? 'met' : 'unmet'}`}>
            <span className="requirement-icon">{isMet ? '✓' : '✗'}</span>
            <span className="requirement-text">{label}</span>
          </li>
        );
      })}
    </ul>
  </div>
);

export default PasswordRequirements;
