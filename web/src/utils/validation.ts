export interface PasswordRequirement {
  label: string;
  isMetPure: (password: string) => boolean;
}

export const PASSWORD_REQUIREMENTS: readonly PasswordRequirement[] = [
  { label: 'At least 8 characters', isMetPure: password => password.length >= 8 },
  { label: 'At least one uppercase letter', isMetPure: password => /[A-Z]/.test(password) },
  { label: 'At least one number', isMetPure: password => /[0-9]/.test(password) },
  {
    label: 'At least one special character',
    isMetPure: password => /[!@#$%^&*()_+\-=[\]{};':"\\|,.<>/?]/.test(password),
  },
];

export const emailErrorPure = (email: string): string => {
  if (!email.trim()) return 'Email is required';
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) return 'Please enter a valid email address';
  return '';
};

export const newPasswordErrorPure = (password: string, confirmation: string): string => {
  if (!password) return 'Password is required';
  if (!PASSWORD_REQUIREMENTS.every(requirement => requirement.isMetPure(password))) {
    return 'Password does not meet all requirements';
  }
  return password === confirmation ? '' : 'Passwords do not match';
};
