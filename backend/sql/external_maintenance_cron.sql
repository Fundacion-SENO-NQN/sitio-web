-- ============================================================================
-- Mantenimiento externo sin despertar Fly.io cuando no hay trabajo pendiente
-- ============================================================================
-- Ejecutar manualmente en Supabase SQL Editor (primero en testing, luego en
-- producción) ANTES de configurar:
--   - FRONTEND_REBUILD_IN_PROCESS=false
--   - INSTAGRAM_MAINTENANCE_IN_PROCESS=false
--   - min_machines_running = 0
--
-- Requisitos en Supabase (plan Free compatible):
--   - Extensiones `pg_cron`, `pg_net` y `supabase_vault` (ya instalada).
--   - Nota del plan Free de Supabase: los proyectos sin actividad durante 7 días
--     se pausan automáticamente y detienen `pg_cron` hasta recibir tráfico.
--
-- Paso 1: Guardar URL base del backend y secreto compartido en Supabase Vault
-- (reemplazar los valores reales y ejecutar UNA VEZ; el mismo secreto va en
--  `fly secrets set INTERNAL_MAINTENANCE_SECRET=...`):
--
--   SELECT vault.create_secret(
--       'https://sitio-web-testing.fly.dev', -- o https://api.fundacionseno.org en prod
--       'internal_maintenance_url',
--       'URL base del backend en Fly.io para tareas de mantenimiento'
--   );
--
--   SELECT vault.create_secret(
--       '<SECRETO_ALEATORIO_MINIMO_32_CARACTERES>',
--       'internal_maintenance_secret',
--       'Bearer token compartido con INTERNAL_MAINTENANCE_SECRET en Fly.io'
--   );
--
-- Si los secretos ya existen, usar `vault.update_secret(...)`.
-- ============================================================================

CREATE EXTENSION IF NOT EXISTS pg_cron WITH SCHEMA pg_catalog;
CREATE EXTENSION IF NOT EXISTS pg_net WITH SCHEMA extensions;

-- ----------------------------------------------------------------------------
-- 1. Despachador de reconstrucción de frontend (cero wakeups si no hay cambios)
-- ----------------------------------------------------------------------------
-- Conserva exactamente el debounce (por defecto 300 s), reintentos (next_attempt_at)
-- y bloqueo atómico (processing / stale 10 min) de `public.frontend_rebuild_state`.
-- Solo realiza el HTTP POST a Fly.io cuando el registro ya está vencido y listo
-- para reclamarse; el reclamo atómico y la llamada al deploy hook siguen viviendo
-- en Rust (`POST /internal/maintenance/frontend-rebuild`), manteniendo idempotencia.
CREATE OR REPLACE FUNCTION public.dispatch_due_frontend_rebuild(
    delay_seconds integer DEFAULT 300
)
RETURNS boolean
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public, extensions, vault
AS $$
DECLARE
    has_due_work boolean;
    base_url text;
    secret text;
BEGIN
    SELECT EXISTS (
        SELECT 1
        FROM public.frontend_rebuild_state
        WHERE id = 1
          AND requested_at IS NOT NULL
          AND requested_at <= clock_timestamp() - (delay_seconds * INTERVAL '1 second')
          AND (triggered_at IS NULL OR requested_at > triggered_at)
          AND (next_attempt_at IS NULL OR next_attempt_at <= clock_timestamp())
          AND (
              processing = false
              OR processing_started_at IS NULL
              OR processing_started_at <= clock_timestamp() - INTERVAL '10 minutes'
          )
    )
    INTO has_due_work;

    IF NOT has_due_work THEN
        RETURN false;
    END IF;

    SELECT decrypted_secret INTO base_url
    FROM vault.decrypted_secrets
    WHERE name = 'internal_maintenance_url'
    LIMIT 1;

    SELECT decrypted_secret INTO secret
    FROM vault.decrypted_secrets
    WHERE name = 'internal_maintenance_secret'
    LIMIT 1;

    IF base_url IS NULL OR secret IS NULL THEN
        RAISE WARNING 'Faltan secretos de Vault internal_maintenance_url / internal_maintenance_secret';
        RETURN false;
    END IF;

    PERFORM net.http_post(
        url := rtrim(base_url, '/') || '/internal/maintenance/frontend-rebuild',
        headers := jsonb_build_object(
            'Authorization', 'Bearer ' || secret,
            'Content-Type', 'application/json'
        ),
        body := '{}'::jsonb,
        timeout_milliseconds := 20000
    );

    RETURN true;
END;
$$;

-- ----------------------------------------------------------------------------
-- 2. Despachador de mantenimiento de Instagram / R2 (cero wakeups si nada vence)
-- ----------------------------------------------------------------------------
-- Solo despierta Fly.io si:
--   a) El token de Instagram vence en menos de 7 días (aprox. 1 vez cada 53 días), o
--   b) Existen lotes en `instagram_publications` sin limpiar con más de 48 horas.
CREATE OR REPLACE FUNCTION public.dispatch_due_instagram_maintenance()
RETURNS boolean
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public, extensions, vault
AS $$
DECLARE
    has_due_work boolean;
    base_url text;
    secret text;
BEGIN
    SELECT (
        EXISTS (
            SELECT 1
            FROM public.social_connections
            WHERE platform = 'instagram'
              AND expires_at > now()
              AND expires_at < now() + INTERVAL '7 days'
        )
        OR EXISTS (
            SELECT 1
            FROM public.instagram_publications
            WHERE temp_cleaned_at IS NULL
              AND created_at < now() - INTERVAL '48 hours'
        )
    )
    INTO has_due_work;

    IF NOT has_due_work THEN
        RETURN false;
    END IF;

    SELECT decrypted_secret INTO base_url
    FROM vault.decrypted_secrets
    WHERE name = 'internal_maintenance_url'
    LIMIT 1;

    SELECT decrypted_secret INTO secret
    FROM vault.decrypted_secrets
    WHERE name = 'internal_maintenance_secret'
    LIMIT 1;

    IF base_url IS NULL OR secret IS NULL THEN
        RAISE WARNING 'Faltan secretos de Vault internal_maintenance_url / internal_maintenance_secret';
        RETURN false;
    END IF;

    PERFORM net.http_post(
        url := rtrim(base_url, '/') || '/internal/maintenance/instagram',
        headers := jsonb_build_object(
            'Authorization', 'Bearer ' || secret,
            'Content-Type', 'application/json'
        ),
        body := '{}'::jsonb,
        timeout_milliseconds := 20000
    );

    RETURN true;
END;
$$;

-- Restringir ejecución exclusivamente a roles administrativos de base de datos.
REVOKE ALL ON FUNCTION public.dispatch_due_frontend_rebuild(integer) FROM PUBLIC;
REVOKE ALL ON FUNCTION public.dispatch_due_instagram_maintenance() FROM PUBLIC;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'anon') THEN
        REVOKE ALL ON FUNCTION public.dispatch_due_frontend_rebuild(integer) FROM anon;
        REVOKE ALL ON FUNCTION public.dispatch_due_instagram_maintenance() FROM anon;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'authenticated') THEN
        REVOKE ALL ON FUNCTION public.dispatch_due_frontend_rebuild(integer) FROM authenticated;
        REVOKE ALL ON FUNCTION public.dispatch_due_instagram_maintenance() FROM authenticated;
    END IF;
END $$;

-- ----------------------------------------------------------------------------
-- 3. Programación idempotente en pg_cron
-- ----------------------------------------------------------------------------
DO $$
DECLARE
    existing_job_id bigint;
BEGIN
    SELECT jobid INTO existing_job_id FROM cron.job WHERE jobname = 'seno_frontend_rebuild_dispatch';
    IF existing_job_id IS NOT NULL THEN
        PERFORM cron.unschedule(existing_job_id);
    END IF;

    SELECT jobid INTO existing_job_id FROM cron.job WHERE jobname = 'seno_instagram_maintenance_dispatch';
    IF existing_job_id IS NOT NULL THEN
        PERFORM cron.unschedule(existing_job_id);
    END IF;

    SELECT jobid INTO existing_job_id FROM cron.job WHERE jobname = 'seno_cron_history_cleanup';
    IF existing_job_id IS NOT NULL THEN
        PERFORM cron.unschedule(existing_job_id);
    END IF;
END $$;

-- Verifica localmente en PostgreSQL cada 1 minuto (0 HTTP si no hay rebuild vencido).
-- Ajustar el parámetro (300) si FRONTEND_REBUILD_DELAY_SECONDS difiere en el ambiente.
SELECT cron.schedule(
    'seno_frontend_rebuild_dispatch',
    '* * * * *',
    $$SELECT public.dispatch_due_frontend_rebuild(300);$$
);

-- Verifica localmente en PostgreSQL cada 6 horas (0 HTTP si no hay token por vencer ni temp >48h).
SELECT cron.schedule(
    'seno_instagram_maintenance_dispatch',
    '0 */6 * * *',
    $$SELECT public.dispatch_due_instagram_maintenance();$$
);

-- Limpia historial de pg_cron >7 días para no consumir cuota de 500 MB en Supabase Free.
SELECT cron.schedule(
    'seno_cron_history_cleanup',
    '0 4 * * *',
    $$DELETE FROM cron.job_run_details WHERE end_time < now() - INTERVAL '7 days';$$
);

-- ============================================================================
-- NOTA FUTURA — WhatsApp (ACTUALMENTE DESACTIVADO; NO EJECUTAR AÚN)
-- ============================================================================
-- Cuando se reactive WhatsApp (services/whatsapp.rs + routes/whatsapp.rs) con
-- min_machines_running = 0 en Fly.io:
--
-- 1. Horario de Argentina (America/Argentina/Buenos_Aires, UTC-3 sin DST):
--    La ventana hábil es lunes a viernes de 10:00 a 14:00 hora Argentina
--    (13:00 a 17:00 UTC). Programar un cron en UTC `*/30 13-16 * * 1-5` y
--    validar dentro de SQL con `(now() AT TIME ZONE 'America/Argentina/Buenos_Aires')`
--    (ISODOW BETWEEN 1 AND 5 AND HOUR >= 10 AND HOUR < 14) para sobrevivir
--    a cualquier cambio futuro de horario de verano.
--
-- 2. Cero wakeups sin destinatarios pendientes:
--    Antes de invocar `POST /internal/maintenance/whatsapp` (autenticado con el
--    mismo INTERNAL_MAINTENANCE_SECRET), consultar en SQL si existe al menos un
--    bingo activo (`NOT COALESCE(cancelled, FALSE) AND late_payment_notice BETWEEN 1 AND 31`)
--    sin registro terminal en `whatsapp_bingo_notices` para el `(period_year, period_month)`
--    correspondiente (reutilizando la lógica de `list_candidate_bingos`).
--
-- 3. Deduplicación mensual e idempotencia:
--    Ya está garantizada atómicamente en PostgreSQL por
--    `CONSTRAINT whatsapp_bingo_notices_unique_period UNIQUE (bingo_id, period_year, period_month)`
--    y el `INSERT ... ON CONFLICT DO UPDATE ... WHERE ... RETURNING id` de
--    `repositories::whatsapp::claim_bingo_notice`. Reintentar el endpoint nunca
--    duplica mensajes ya enviados/entregados/leídos/fallidos/desconocidos, y solo
--    reintenta `transient_error` o `processing` vencido (>30 min) hasta `attempts < 2`.
-- ============================================================================
