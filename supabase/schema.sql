-- =============================================================================
--  Horizon — schéma Supabase
--  À coller UNE SEULE FOIS dans : Supabase Dashboard > SQL Editor > New query > Run
--  Aucun secret ici : ce fichier peut être versionné.
-- =============================================================================
--
--  Modèle d'identité :
--    * L'authentification se fait par email + mot de passe (Supabase Auth).
--      Mais l'email d'auth renseigné par le client est SYNTHÉTIQUE :
--        <pseudo>@horizon.invalid
--      pour que le joueur se connecte avec SON PSEUDO (jamais son email réel),
--      et pour ne jamais exposer d'email réellement exploitable côté Auth.
--    * L'email réel, lui, est stocké dans public.players.contact_email (privé,
--      lu seulement par son propriétaire) — utile plus tard (récupération,
--      contact). Il n'est JAMAIS dans auth.users.
--    * Le pseudo est l'identité publique (unique, insensible à la casse) :
--      on ajoute un ami par pseudo, qui résout vers public_key (la clé
--      Ed25519 qui alimente le Code Ami existant).
--
--  Avant de lancer ce SQL, dans Authentication > Providers > Email :
--    désactiver « Confirm email » (sinon signUp ne renvoie pas de session).
-- =============================================================================

-- Pseudo insensible à la casse (« Bob » == « bob »).
create extension if not exists citext;

-- -----------------------------------------------------------------------------
--  Table des joueurs (une ligne par compte, créée par le trigger ci-dessous).
-- -----------------------------------------------------------------------------
create table if not exists public.players (
  id            uuid primary key references auth.users (id) on delete cascade,
  username      citext not null unique,
  contact_email citext not null,
  public_key    text   not null default '',
  created_at    timestamptz not null default now(),
  last_seen     timestamptz,
  constraint players_username_len   check (char_length(username) between 3 and 16),
  constraint players_username_chars check (username ~ '^[A-Za-z0-9_-]+$')
);

comment on table  public.players is 'Un compte Horizon : pseudo public unique + clé Ed25519 + email réel privé.';
comment on column public.players.username      is 'identité publique, unique, insensible à la casse';
comment on column public.players.contact_email is 'email réel, privé (jamais dans auth.users)';
comment on column public.players.public_key    is 'clé publique Ed25519 (hex) — la base du Code Ami';

-- -----------------------------------------------------------------------------
--  RLS : un joueur lit l'annuaire public, n'écrit que sa propre ligne.
-- -----------------------------------------------------------------------------
alter table public.players enable row level security;

drop policy if exists players_select on public.players;
create policy players_select on public.players
  for select to authenticated
  using (true);                       -- annuaire public (colonnes filtrées plus bas)

drop policy if exists players_insert_self on public.players;
create policy players_insert_self on public.players
  for insert to authenticated
  with check (auth.uid() = id);

drop policy if exists players_update_self on public.players;
create policy players_update_self on public.players
  for update to authenticated
  using (auth.uid() = id)
  with check (auth.uid() = id);

-- -----------------------------------------------------------------------------
--  Privilèges par colonne : le grand public ne voit JAMAIS contact_email.
-- -----------------------------------------------------------------------------
revoke all on public.players from anon, authenticated;

grant select (id, username, public_key, created_at, last_seen) on public.players to authenticated;
grant insert (id, username, contact_email, public_key)          on public.players to authenticated;
grant update (public_key, last_seen)                            on public.players to authenticated;

-- -----------------------------------------------------------------------------
--  RPC : le pseudo est-il déjà pris ?  (pré-vérification avant signUp)
-- -----------------------------------------------------------------------------
create or replace function public.username_taken(p_username text)
returns boolean
language sql
security definer
set search_path = public
as $$
  select exists (
    select 1 from public.players where username = p_username::citext
  );
$$;

revoke all on function public.username_taken(text) from public;
grant execute on function public.username_taken(text) to anon, authenticated;

-- -----------------------------------------------------------------------------
--  Trigger : à l'inscription, créer la ligne public.players depuis les
--  métadonnées envoyées par le client (username, contact_email, public_key).
-- -----------------------------------------------------------------------------
create or replace function public.handle_new_user()
returns trigger
language plpgsql
security definer
set search_path = public
as $$
begin
  insert into public.players (id, username, contact_email, public_key)
  values (
    new.id,
    coalesce(new.raw_user_meta_data ->> 'username',      split_part(new.email, '@', 1)),
    coalesce(new.raw_user_meta_data ->> 'contact_email', new.email),
    coalesce(new.raw_user_meta_data ->> 'public_key',    '')
  )
  on conflict (id) do nothing;
  return new;
end;
$$;

drop trigger if exists on_auth_user_created on auth.users;
create trigger on_auth_user_created
  after insert on auth.users
  for each row execute function public.handle_new_user();

-- -----------------------------------------------------------------------------
--  Optionnel : résoudre pseudo -> clé publique en une RPC (l'annuaire public
--  le permet déjà via PostgREST, mais la RPC est plus simple côté client).
-- -----------------------------------------------------------------------------
create or replace function public.public_key_of(p_username text)
returns text
language sql
security definer
set search_path = public
as $$
  select public_key from public.players where username = p_username::citext;
$$;

revoke all on function public.public_key_of(text) from public;
grant execute on function public.public_key_of(text) to authenticated;

-- =============================================================================
--  Fin. Vérifie : Table Editor > public.players doit exister.
-- =============================================================================
