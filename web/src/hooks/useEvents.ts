import { useEffect } from 'react';
import { eventService } from '../services/eventService';
import type { EventMessage, EventType } from '../types';

export const useEvents = (
  isEnabled: boolean,
  types: readonly EventType[],
  onEvent: (message: EventMessage) => void
): void => {
  useEffect(() => {
    if (!isEnabled) return;
    return eventService.subscribe(types, onEvent);
  }, [isEnabled, types, onEvent]);
};
