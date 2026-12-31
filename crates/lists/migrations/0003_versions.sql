CREATE TABLE versions (
    user_id integer PRIMARY KEY CHECK (user_id > 0),
    version integer NOT NULL CHECK (version > 0)
);
