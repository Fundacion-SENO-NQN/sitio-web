-- Índices recomendados para acelerar las consultas de historial por servicio y usuario.
-- Ejecutar en Supabase SQL Editor si todavía no existen.

BEGIN;

CREATE INDEX IF NOT EXISTS idx_history_service_created_at
    ON public.history (service_id, created_at DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_history_user_id
    ON public.history (user_id);

CREATE INDEX IF NOT EXISTS idx_history_service_method_created_at
    ON public.history (service_id, method, created_at DESC, id DESC);

COMMIT;
