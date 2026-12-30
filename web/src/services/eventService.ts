import type { EventMessage, EventType } from '../types';
import { endSession, isUnauthenticatedPure, type GraphqlResult } from './api';

const RECONNECT_ATTEMPTS_MAX = 100;
const RECONNECT_DELAY_MS_MIN = 1_000;
const RECONNECT_DELAY_MS_MAX = 30_000;
const PING_INTERVAL_MS = 20_000;

const SUBSCRIPTIONS: Record<string, string> = {
  todoEvents: 'subscription { todoEvents { type data { date } timestamp } }',
  laterListEvents: 'subscription { laterListEvents { type data { listId action } timestamp } }',
  routineEvents: 'subscription { routineEvents { type data { routineId action } timestamp } }',
};

interface SocketMessage {
  type: string;
  id?: string;
  payload?: GraphqlResult;
}

interface Handler {
  types: readonly EventType[];
  callback: (message: EventMessage) => void;
}

const socketUrlPure = (protocol: string, host: string): string =>
  `${protocol === 'https:' ? 'wss' : 'ws'}://${host}/ws`;

const reconnectDelayMsPure = (attempt: number): number =>
  Math.min(RECONNECT_DELAY_MS_MIN * 2 ** Math.min(attempt, 10), RECONNECT_DELAY_MS_MAX);

class EventService {
  private token: string | null = null;
  private socket: WebSocket | null = null;
  private handlers = new Set<Handler>();
  private reconnectAttempts = 0;
  private reconnectTimer: number | undefined;
  private pingTimer: number | undefined;
  private isSilentSincePing = false;

  connect(token: string): void {
    if (this.token === token) return;
    this.disconnect();
    this.token = token;
    this.open(token);
  }

  disconnect(): void {
    this.token = null;
    this.reconnectAttempts = 0;
    this.close();
  }

  subscribe(types: readonly EventType[], callback: Handler['callback']): () => void {
    const handler = { types, callback };
    this.handlers.add(handler);
    return () => {
      this.handlers.delete(handler);
    };
  }

  private open(token: string): void {
    const url = socketUrlPure(window.location.protocol, window.location.host);
    const socket = new WebSocket(url, 'graphql-transport-ws');
    this.socket = socket;
    socket.onopen = () => {
      this.send({ type: 'connection_init', payload: { Authorization: `Bearer ${token}` } });
      this.isSilentSincePing = false;
      this.pingTimer = window.setInterval(() => this.ping(), PING_INTERVAL_MS);
    };
    socket.onmessage = event => {
      this.isSilentSincePing = false;
      this.receive(JSON.parse(event.data));
    };
    socket.onclose = () => this.reconnect();
  }

  private close(): void {
    window.clearTimeout(this.reconnectTimer);
    window.clearInterval(this.pingTimer);
    if (!this.socket) return;
    this.socket.onopen = null;
    this.socket.onmessage = null;
    this.socket.onclose = null;
    this.socket.close();
    this.socket = null;
  }

  private reconnect(): void {
    this.close();
    const token = this.token;
    if (!token || this.reconnectAttempts >= RECONNECT_ATTEMPTS_MAX) return;
    const delay = reconnectDelayMsPure(this.reconnectAttempts);
    this.reconnectAttempts += 1;
    this.reconnectTimer = window.setTimeout(() => this.open(token), delay);
  }

  private ping(): void {
    if (this.isSilentSincePing) {
      this.reconnect();
      return;
    }
    this.isSilentSincePing = true;
    this.send({ type: 'ping' });
  }

  private send(message: object): void {
    if (this.socket?.readyState === WebSocket.OPEN) {
      this.socket.send(JSON.stringify(message));
    }
  }

  private receive(message: SocketMessage): void {
    switch (message.type) {
      case 'connection_ack':
        Object.entries(SUBSCRIPTIONS).forEach(([id, query]) => {
          this.send({ id, type: 'subscribe', payload: { query } });
        });
        break;
      case 'ping':
        this.send({ type: 'pong' });
        break;
      case 'pong':
        this.reconnectAttempts = 0;
        break;
      case 'next':
        this.deliver(message);
        break;
      case 'error':
      case 'complete':
        this.reconnect();
        break;
    }
  }

  private deliver({ id, payload }: SocketMessage): void {
    if (!id || !payload) return;
    if (isUnauthenticatedPure(payload)) {
      this.disconnect();
      endSession();
      return;
    }
    const event = payload.data?.[id] as EventMessage | undefined;
    if (!event) return;
    this.handlers.forEach(handler => {
      if (handler.types.includes(event.type)) handler.callback(event);
    });
  }
}

export const eventService = new EventService();
