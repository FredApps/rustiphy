-- Doc.
-- More.
CREATE TABLE users (
  id INT PRIMARY KEY,
  name TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app.orders (
  id INT,
  user_id INT REFERENCES users(id)
);

CREATE VIEW active_users AS SELECT * FROM users;

CREATE INDEX idx_name ON users (name);

CREATE OR REPLACE FUNCTION add_one(x INT) RETURNS INT AS $$
BEGIN
  RETURN x + 1;
END;
$$ LANGUAGE plpgsql;

CREATE TYPE mood AS ENUM ('a', 'b');

SELECT count(*) FROM users;
