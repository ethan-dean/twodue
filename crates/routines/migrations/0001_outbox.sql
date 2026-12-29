CREATE TABLE outbox_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id integer NOT NULL CHECK (user_id > 0),
    payload text NOT NULL
);
