import { dateCarousel } from '../components/dateCarousel';
import { dateNavigator } from '../components/dateNavigator';
import { appHeader } from '../components/header';
import { errorBanner, loading } from '../components/status';
import { todoDays } from '../components/todoDays';
import { element } from '../core/element';
import { show } from '../core/regions';
import { watch } from '../core/state';
import { todoStore } from '../stores/todoStore';
import { mobileWidth } from '../utils/width';

export const todosPage = (): HTMLElement => {
  const isMobile = mobileWidth();
  watch(
    () => isMobile() && todoStore.viewMode.read() !== 1,
    isTooWide => isTooWide && todoStore.setViewMode(1)
  );
  return element(
    'div',
    { class: 'todos-page' },
    appHeader(
      '/app',
      show(() => !isMobile(), dateNavigator)
    ),
    element(
      'main',
      { class: 'app-main' },
      show(isMobile, dateCarousel),
      errorBanner(() => todoStore.error.read()),
      show(
        () => todoStore.isWaiting(),
        () => loading('Loading todos...'),
        todoDays
      )
    )
  );
};
