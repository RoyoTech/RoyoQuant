-- Run once as database administrator inside the dedicated royoquant database.
BEGIN;
DO $$ BEGIN
  IF current_database() <> 'royoquant' THEN RAISE EXCEPTION 'wrong database'; END IF;
END $$;
REVOKE ALL ON DATABASE royoquant FROM PUBLIC;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT CONNECT ON DATABASE royoquant TO rq_intake;
CREATE SCHEMA course;
CREATE TABLE course.enrolment (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  email text UNIQUE NOT NULL CHECK (email = lower(btrim(email)) AND length(email) <= 254),
  full_name text NOT NULL CHECK (length(full_name) BETWEEN 1 AND 120),
  experience text NOT NULL CHECK (length(experience) BETWEEN 1 AND 120),
  consent_at timestamptz NOT NULL DEFAULT now(),
  consent_version text NOT NULL DEFAULT 'landing-v1',
  confirmation text NOT NULL DEFAULT 'pending' CHECK (confirmation IN ('pending','sent','failed')),
  notification text NOT NULL DEFAULT 'pending' CHECK (notification IN ('pending','sent','failed')),
  updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE FUNCTION course.register(payload jsonb) RETURNS boolean
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
BEGIN
  IF payload->'consent' IS DISTINCT FROM 'true'::jsonb OR payload->>'source' IS DISTINCT FROM 'royoquant'
     OR (payload->>'email') !~ '^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+[.][a-zA-Z]{2,63}$' THEN
    RAISE EXCEPTION 'invalid registration';
  END IF;
  INSERT INTO course.enrolment(email, full_name, experience)
  VALUES (lower(btrim(payload->>'email')), btrim(payload->>'name'), btrim(payload->>'level'))
  ON CONFLICT (email) DO NOTHING;
  RETURN FOUND;
END $$;
CREATE FUNCTION course.delivery(address text, customer boolean, ok boolean) RETURNS boolean
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE outcome text := CASE WHEN ok THEN 'sent' ELSE 'failed' END;
BEGIN
  UPDATE course.enrolment SET confirmation = CASE WHEN customer THEN outcome ELSE confirmation END,
    notification = CASE WHEN NOT customer THEN outcome ELSE notification END, updated_at = now()
  WHERE email = lower(address) AND (CASE WHEN customer THEN confirmation ELSE notification END) = 'pending';
  RETURN FOUND;
END $$;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA course FROM PUBLIC;
GRANT USAGE ON SCHEMA course TO rq_intake;
GRANT EXECUTE ON FUNCTION course.register(jsonb), course.delivery(text,boolean,boolean) TO rq_intake;
COMMIT;
