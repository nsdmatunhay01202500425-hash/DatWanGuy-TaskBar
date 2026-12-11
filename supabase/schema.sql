-- Run in Supabase SQL Editor. Create an Auth user separately.
create table if not exists public.companion_snapshots (
  user_id uuid primary key references auth.users(id) on delete cascade,
  data jsonb not null check (jsonb_typeof(data) = 'object'),
  updated_at timestamptz not null default now()
);
alter table public.companion_snapshots enable row level security;
revoke all on public.companion_snapshots from anon, authenticated;
grant select, insert, update, delete on public.companion_snapshots to authenticated;
drop policy if exists own_snapshot on public.companion_snapshots;
create policy own_snapshot on public.companion_snapshots for all to authenticated
using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);
