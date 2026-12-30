import React, { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { ArrowLeft, Moon, Sun, LogOut } from 'lucide-react';
import AccentColorPicker from '../components/AccentColorPicker';
import DataSettings from '../components/DataSettings';
import { SettingButton, SettingItem } from '../components/SettingItem';
import TimezoneSelector from '../components/TimezoneSelector';
import { useAuth } from '../context/AuthContext';
import { useTheme } from '../context/ThemeContext';
import { userApi } from '../services/userApi';

const Preferences: React.FC = () => {
  const { user } = useAuth();
  const { theme, toggleTheme } = useTheme();
  const [timezone, setTimezone] = useState(user?.timezone ?? 'UTC');
  const isLight = theme === 'light';
  const ThemeIcon = isLight ? Moon : Sun;

  const changeTimezone = (next: string): void => {
    setTimezone(next);
    userApi
      .updateTimezone(next)
      .catch(error => console.error('Failed to update the timezone:', error));
  };

  return (
    <div className="settings-group">
      <h3>Preferences</h3>
      <SettingItem label="Theme" value={isLight ? 'Light Mode' : 'Dark Mode'}>
        <SettingButton onClick={toggleTheme} title={`Switch to ${isLight ? 'dark' : 'light'} mode`}>
          {isLight ? 'Switch to Dark' : 'Switch to Light'} <ThemeIcon size={16} />
        </SettingButton>
      </SettingItem>
      <SettingItem label="Accent Color">
        <AccentColorPicker />
      </SettingItem>
      <SettingItem label="Timezone">
        <TimezoneSelector value={timezone} onChange={changeTimezone} />
      </SettingItem>
    </div>
  );
};

const SettingsPage: React.FC = () => {
  const { user, logout } = useAuth();
  const navigate = useNavigate();

  return (
    <div className="settings-page">
      <header className="app-header">
        <div className="header-content">
          <div className="header-left">
            <button onClick={() => navigate('/app')} className="btn-icon" title="Back to Todos">
              <ArrowLeft size={24} />
            </button>
            <h1>Settings</h1>
          </div>
        </div>
      </header>
      <main className="app-main settings-container">
        <div className="settings-card">
          <div className="user-profile-section">
            <div className="avatar-large">{user?.email.charAt(0).toUpperCase()}</div>
            <h2 className="user-email-large">{user?.email}</h2>
          </div>
          <Preferences />
          <DataSettings />
          <div className="settings-group">
            <h3>Account</h3>
            <SettingItem label="Sign Out" description="Log out of your account on this device">
              <SettingButton onClick={logout} className="btn-logout">
                Logout <LogOut size={16} />
              </SettingButton>
            </SettingItem>
          </div>
        </div>
      </main>
    </div>
  );
};

export default SettingsPage;
