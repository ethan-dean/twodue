import './index.css';
import { app } from './app';
import { startEvents } from './core/events';
import { startRouter } from './core/router';
import { flush, Scope } from './core/state';
import { eventService } from './services/eventService';
import { listStore } from './stores/listStore';
import { routineStore } from './stores/routineStore';
import { session } from './stores/session';
import { theme } from './stores/theme';
import { todoStore } from './stores/todoStore';
import { startClock } from './utils/clock';
import './App.css';

const stores = [todoStore, listStore, routineStore];

startEvents();
startRouter();
startClock();
theme.start();
eventService.watchReturns();
stores.forEach(store => store.listen());
session.start(
  () => stores.forEach(store => store.start()),
  () => stores.forEach(store => store.clear())
);
new Scope().run(() => document.getElementById('root')!.replaceWith(app()));
flush();
