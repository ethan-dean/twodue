import React, { type ReactNode } from 'react';
import { classesPure } from '../utils/classes';

interface SettingItemProps {
  label: string;
  value?: string;
  description?: string;
  isColumn?: boolean;
  children: ReactNode;
}

export const SettingItem: React.FC<SettingItemProps> = ({ label, isColumn, ...props }) => (
  <div className={classesPure('setting-item', isColumn && 'setting-item-column')}>
    <div className="setting-info">
      <span className="setting-label">{label}</span>
      {props.value && <span className="setting-value">{props.value}</span>}
      {props.description && <span className="setting-description">{props.description}</span>}
    </div>
    {props.children}
  </div>
);

interface SettingButtonProps {
  className?: string;
  title?: string;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}

export const SettingButton: React.FC<SettingButtonProps> = ({
  className = 'btn-secondary',
  ...button
}) => (
  <button
    className={className}
    style={{ display: 'flex', alignItems: 'center', gap: '0.5rem' }}
    {...button}
  />
);
