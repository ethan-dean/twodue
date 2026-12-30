import { PointerSensor, useSensor, useSensors } from '@dnd-kit/core';

const DRAG_DISTANCE_MIN = 8;

export const useDragSensors = () =>
  useSensors(useSensor(PointerSensor, { activationConstraint: { distance: DRAG_DISTANCE_MIN } }));
