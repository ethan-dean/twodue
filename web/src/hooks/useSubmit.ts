import { useState } from 'react';
import { errorMessagePure } from '../services/api';

export const useSubmit = () => {
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState('');

  const submit = async (action: () => Promise<void>): Promise<void> => {
    if (isSubmitting) return;
    setIsSubmitting(true);
    setError('');
    try {
      await action();
    } catch (failure) {
      setError(errorMessagePure(failure));
    } finally {
      setIsSubmitting(false);
    }
  };

  return { isSubmitting, error, setError, submit };
};
