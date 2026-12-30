import operationIds from './operations.json';

const REQUEST_TIMEOUT_MS = 95_000;
const UNEXPECTED_ERROR = 'An unexpected error occurred.';

interface GraphqlError {
  message: string;
  extensions?: { code?: string };
}

export interface GraphqlResult {
  data?: Record<string, unknown> | null;
  errors?: GraphqlError[];
}

export const isUnauthenticatedPure = (result: GraphqlResult): boolean =>
  result.errors?.some(error => error.extensions?.code === 'UNAUTHENTICATED') ?? false;

export const endSession = (): void => {
  localStorage.removeItem('token');
  localStorage.removeItem('user');
  window.location.href = '/login';
};

const requestHeadersPure = (token: string | null): Record<string, string> => ({
  'Content-Type': 'application/json',
  ...(token ? { Authorization: `Bearer ${token}` } : {}),
});

export type Operation = keyof typeof operationIds;

export const operationPure = (operation: Operation): { extensions: { id: string } } => ({
  extensions: { id: operationIds[operation] },
});

const send = async (
  operation: Operation,
  variables: Record<string, unknown>
): Promise<GraphqlResult> => {
  let response: Response;
  try {
    response = await fetch('/graphql', {
      method: 'POST',
      headers: requestHeadersPure(localStorage.getItem('token')),
      body: JSON.stringify({ ...operationPure(operation), variables }),
      signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
    });
  } catch {
    throw new Error('Could not reach the server. Please try again.');
  }
  try {
    return await response.json();
  } catch {
    throw new Error('Server error. Please try again later.');
  }
};

export const request = async <T>(
  operation: Operation,
  variables: Record<string, unknown> = {}
): Promise<T> => {
  const result = await send(operation, variables);
  if (isUnauthenticatedPure(result)) {
    endSession();
  }
  if (result.errors?.length) {
    throw new Error(result.errors[0].message || UNEXPECTED_ERROR);
  }
  if (!result.data || !(operation in result.data)) {
    throw new Error(UNEXPECTED_ERROR);
  }
  return result.data[operation] as T;
};

export const errorMessagePure = (error: unknown): string =>
  error instanceof Error && error.message ? error.message : UNEXPECTED_ERROR;
