import { useEffect } from 'react';
import { useNavigate } from 'react-router-dom';

const selectedIdPure = (ids: number[], candidates: (string | null | undefined)[]): number | null =>
  candidates.map(Number).find(id => ids.includes(id)) ?? ids[0] ?? null;

export const useSelectedId = (
  ids: number[],
  urlId: string | undefined,
  basePath: string,
  storageKey: string
): number | null => {
  const navigate = useNavigate();
  const selectedId = selectedIdPure(ids, [urlId, localStorage.getItem(storageKey)]);

  useEffect(() => {
    if (selectedId === null) return;
    localStorage.setItem(storageKey, String(selectedId));
    if (Number(urlId) !== selectedId) navigate(`${basePath}/${selectedId}`, { replace: true });
  }, [selectedId, urlId, basePath, storageKey, navigate]);

  return selectedId;
};
